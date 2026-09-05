# ÉTAPE 4 — La portée, les nombres, la surface, le temps, la source

> **Réécrite le 4 septembre 2026** contre `../REALISATION-FINALE.md` (D45, D46). **⚠️ Les
> colonnes `negated`/`tense`/`modality`/`aspect`/`quantifier` de l'ancienne version sont
> remplacées par des parties** : avec le hash-consing, « mange » et « ne mange pas »
> doivent avoir deux empreintes.

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. La thèse en
miniature : *« No dog can fly » est stocké, et « les chiens volent-ils ? » répond non.*
Puis les nombres (« plus d'une heure », « 20 kg »), les traits de surface, le texte
d'origine, la date et la provenance.

**Le contrat, c'est les tests** : `code/tests/scope.rs` (T4.1–T4.13), écrits par
l'assistant au démarrage. Étapes 1–3 vertes, inchangées, à chaque pas.

| Commande | Quoi |
|---|---|
| `cargo test --test scope` | les 13 tests de l'étape |
| `cargo test` | tout — les étapes précédentes ne bougent pas |

---

## L'architecture — deux familles : ce qui fait l'identité, ce qui ne la fait pas

```
                    ┌──────────────── fait partie de L'IDENTITÉ (dans le squelette, D45) ──────────────┐
                    │  polarité: non · modalité: possible · temps: passé · aspect: en_cours              │
                    │  quant: tous (sur le GROUPE-argument) · nombre: 20.5 · cmp: > · contexte: doc42   │
                    └────────────────────────────────────────────────────────────────────────────────────┘
  composé  ──────── parts ─────►  des PARTIES vers des NOTIONS RÉSERVÉES (internées dans new())
     │
     └────────────── colonnes creuses (à côté, le défaut jamais stocké — PAS l'identité) ──────────────
                       numeric[notion-nombre] = f64       seen[composé] = (jour, jour)
                       provenance[composé] = [doc; 8]     surface[(composé, langue)] = texte
                       traits[(composé, langue, trait)] = histogramme
```

- **Le défaut est l'absence** : un événement affirmatif, présent, factuel n'a **aucune**
  partie de portée. C'est le creux par absence — exactement l'esprit de la colonne
  creuse, sans colonne.
- **D2 respecté** : la négation est une partie de l'**événement**, la quantification une
  partie du **groupe-argument** (`chat{quant: tous}`). Ne les mets pas ailleurs.
- **Les nombres sont des nœuds** : `1` est une notion (étiquette "1" dans toutes les
  langues — une ancre d'alignement gratuite, SPEC 2.6.6) ; sa valeur est dans `numeric`.

## L'objet en mémoire, avec des valeurs

Après *« No dog can fly »* — `fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}` :

```
g  = 30 → Node { head: Some(dog), parts: [(quant, aucun)], count 1 }
e  = 31 → Node { head: Some(fly), parts: [(agent, 30), (modalité, possible), (polarité, non)], count 1 }
nodes[non].occurrences      = { polarité: Open{31} }       ← « tous les événements niés » = une lecture
nodes[dog].outbound         = { agent: { fly → 1 } }       ← la projection passe par le groupe
```

Et *« plus d'une heure »* — `q = heure{nombre: 1, cmp: >}` :

```
notion 1  : étiquette "1", numeric[1] = 1.0
q = 32 → Node { head: Some(heure), parts: [(nombre, 1), (cmp, >)], count 1 }
```

`heure{1}`, `heure{1, >}` et `heure{2}` sont trois ids : l'identité reste exacte, la
valeur reste un nombre.

---

## Pas 1 — `lib.rs` : les notions réservées de portée, et leurs lecteurs

1. Dans `Takalaya::new()`, interner — dans cet ordre, après les rôles — les notions :
   `non`, `possible`, `obligatoire`, `souhaitable`, `passé`, `futur`, `en_cours`, `tous`,
   `certains`, `aucun`, `la_plupart`, et les comparateurs `=`, `>`, `<`, `≈`, `≥`, `≤`.
   Garde leurs ids dans un petit struct `Reserved { non: NodeId, … }` de la façade.
2. Les lecteurs, sur un composé : `is_negated(id) -> bool` (= la tranche structure contient
   `(polarité, non)`) ; `modality(id) -> Option<&str>`, `tense(id)`, `aspect(id)` — la
   partie si présente, rendue par son nom, sinon `None` (le défaut) ; `quantifier(group)`.
   *Idiome :* `self.memory.out(id).get(Key::new(STRUCTURE, self.roles.polarite, self.reserved.non)).is_some()`.

**Piège :** ces lecteurs ne font que **lire** `parts`. Aucune colonne, aucune écriture :
la portée est posée par `compound` comme n'importe quelle partie.

**Vert quand :** `cargo test --test scope t4_01 t4_02 t4_03 t4_04 t4_05` —
T4.1 (*No dog can fly* : `is_negated`, `modality == Some("possible")`, `quantifier(g) ==
Some("aucun")`, et `matching(Some("fly"), [("agent","dog")], forbidden = [("polarité","non")])`
→ **vide**) ; T4.2 (*Robert can swim*) ; T4.3 (*All* ≠ *Some* : deux ids — ex-D27
**tranché** : la quantification est dans l'empreinte) ; T4.4 (`tense == Some("passé")` ;
l'événement neutre rend `None` et sa tranche structure n'a pas de `temps`) ; T4.5 (`save`/`load`
— rien à faire : les parties sont dans le squelette).

---

## Pas 2 — `memory.rs` + `lib.rs` : les nombres et les quantités

- `Memory` : `numeric: FxHashMap<NodeId, f64>` ; `set_numeric(id, v)`, `numeric(id) -> Option<f64>`.
- `Takalaya::number(&mut self, text: &str) -> Result<NodeId, TakalayaError>` : interner
  l'étiquette ; si la notion est neuve, `text.parse::<f64>()` → `set_numeric`, sinon
  `TakalayaError::NotANumber` (variante à ajouter — c'est une erreur de **traduction**,
  donc de la façade, D33).
- `Takalaya::quantity(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, TakalayaError>`
  = `number(value)` puis `compound_ids(unit, [(nombre, n), (cmp, c)?], 1)`.
- `Takalaya::quantities_of(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>, Count)>` :
  suivre le profil `source →role→ ?` ; ne garder que les cibles qui sont des unités
  ayant des composés-quantités (`in[x].slice(STRUCTURE ‖ kind)` de l'unité) reliés à la source…
  **plus simple** : la quantité est **elle-même la cible** du lien de profil —
  `accumulate_role_id("lynx", "weight", q)` où `q` est l'id du composé `kg{20}` ; alors
  `quantities_of` = les cibles de `links(source, role)` qui sont des composés à partie
  `nombre`, rendues `(valeur, unité, cmp, compte)`. Fais comme ça.
- `mean_quantity(source, role) -> Option<(f64, &str)>` : la moyenne pondérée par les
  comptes (D23 : une **lecture**, rien de stocké).
- Les comparatifs (C7) : un composé `compare{is_a: faster, greater: dog, lesser: cat,
  axis: speed}` — rôles réservés `greater`, `lesser`, `axis` à ajouter aux 18. Rien de neuf.

**Vert quand :** `t4_06` (`quantity("kg","20",None)` deux fois → même id ;
`numeric(number("20")) == Some(20.0)` ; `number("abc")` → `Err(NotANumber)`), `t4_07`
(`heure{1,>}` ≠ `heure{1}` ≠ `heure{2}`), `t4_08` (`kg{20}` ×3 et `kg{25}` ×1 →
`mean_quantity == (21.25, "kg")`), `t4_09` (`to_text` montre `--weight--> kg{nombre: 20}` ;
`numeric` conservé par `save`/`load`).

---

## Pas 3 — `memory.rs` : les traits de surface, par langue (D4)

```rust
pub type TraitId = u8;    // Number 0, Definite 1, Inflection 2, Degree 3, Register 4, Case 5
traits: FxHashMap<(NodeId, LangId, TraitId), FxHashMap<u8, Count>>,   // → histogramme catégorie → compte
pub fn add_trait(&mut self, id, lang, t: TraitId, category: u8)          // +1
pub fn traits(&self, id, lang, t) -> Option<&FxHashMap<u8, Count>>
```

La langue est `0` à l'étape 4 (une seule) ; l'étape 7 en ajoute sans toucher à la clé.

**Vert quand :** `t4_10` (10× *cats run*, 3× *cat runs* sur le même composé →
`{plural: 10, singular: 3}` ; un composé neutre → `None`).

---

## Pas 4 — `memory.rs` : le timecode et la provenance, par composé (D28, D29)

```rust
seen:       FxHashMap<NodeId, (u32, u32)>,             // premier / dernier jour depuis 2000-01-01
provenance: FxHashMap<NodeId, Vec<DocId>>,             // bornée à 8 (garder les 8 premières)
```

`DocId = u32`, alloué par une seconde `Symbols`-like `sources` (un chemin de fichier
répété un million de fois coûterait un million de `String`). **Par composé, pas par
arête** : les arêtes de profil ne portent que des comptes — la provenance d'un lien se
lit par les occurrences qui l'ont produit.

- `Takalaya::compound_at(…, day: u32)` et `compound_from(…, doc: &str)` : `compound` puis
  `seen` (min/max) et `provenance` (push si `< 8`). **Jamais d'horloge** dans le stockage :
  la date est un paramètre, sinon les tests ne sont pas reproductibles.
- `weight_recent(id, now, half_life_days) -> f32` = `count × 2^(−(now − dernier)/demi-vie)`
  — un score calculé, le compte stocké reste entier.

**Vert quand :** `t4_11` (*pluto is_a planet* jour 1000 compte 50 000, et le même **nié**
jour 9000 compte 200 → deux composés ; `weight_recent` au jour 9100, demi-vie 365, classe
le nié au-dessus ; l'ancien reste lisible avec sa date), `t4_12` (20 documents → 8 gardés).

---

## Pas 5 — `memory.rs` : la surface, par langue (D25)

`surface: FxHashMap<(NodeId, LangId), Box<str>>` — le texte ou le fragment de code d'un
composé, **opaque** (takalaya ne le parse jamais), une par langue (`fr`, `rust`,
`python` sont des langues, SPEC 2.6.6). `set_surface(id, lang, text)` ne remplace pas
une surface existante (la **première** gagne ; la provenance garde les autres documents) ;
`surface(id, lang) -> Option<&str>`.

**Vert quand :** `t4_13` (`set_surface(e, rust, "let f = File::open(path)?;")` relu
identique après `save`/`load` ; `surface(e, python) == None`). **L'étape 4 est finie.**

---

## Fin d'étape

- [ ] `scope` 13/13 · étapes 1–3 vertes · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : ex-D27 tranché (quantification = partie), D28/D29 « par
      composé », D23 « moyenne = lecture », D25 « par langue »
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Ce qu'elle lit d'ici |
|---|---|
| **5 — parcours** | `numeric` pour `Compare` ; `matching(…, forbidden = [(polarité, non)])` par défaut ; `weight_recent` pour la révision de croyance |
| **7 — langues** | `traits` et `surface` déjà indexés par langue |
| **8 — nuit** | `seen`/`provenance` pour la consolidation ; les composés niés pour `exceptions` |

Le vocabulaire : *portée* = les parties de polarité/modalité/temps/aspect/quantification ;
*réservée* = une notion internée par `new()` dont l'id est connu de la façade ;
*colonne creuse* = une `HashMap` d'ids à côté du graphe où le défaut n'est jamais stocké.

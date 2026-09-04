# ÉTAPE 4 — La portée de vérité, la surface, le temps, la source

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. Négation,
modalité, temps, quantification (D2) ; les traits de surface (D4) ; le timecode (5.8) ; la
provenance (5.9). **Ajouté le 30 août 2026** : les **quantités** (`20 kg`, B4.5) et la
**surface** d'un événement (texte ou code, B4.6) — nécessaires à la comparaison
(SPEC 3.5.11.7) et à la génération (SPEC 3.6.1).

**Prérequis :** étape 3 verte.

> **⚠️ À réviser avant de coder (04/09/2026, `MODELE.md` §7.1, SPEC 2.6.6) :** B4.5 —
> quantité = `(valeur, comparateur)` ; B4.2/B4.6 — traits de surface et surface indexés
> par `(cible, langue)`.

**Exercice de l'étape — les six inversions :** *No dog can fly*, *Robert can swim*,
*All cats hunt* ≠ *Some cats hunt*, *Rome was the capital*, *dogs are faster than
cats*, *the highest mountain*.

**Où ça s'écrit (règle des couches, D33) :** toutes les colonnes de cette étape sont
**en ids → dans `Memory`**, avec des écritures/lectures en ids ; `Takalaya` fournit les
enveloppes en chaînes (c'est elle qu'appellent les exemples de tests ci-dessous) et
étend `Snapshot`/`to_text`.

---

## La machinerie de l'étape : la colonne creuse

**Ce que c'est.** Une `HashMap<u32, V>` (ou `HashSet<u32>` quand V est un booléen) à
côté du graphe, où **le défaut n'est jamais stocké**. Sur 1 000 000 d'événements dont
150 000 sont niés :

```
negated : HashSet<u32>  { 3, 17, 204, … }        ← 150 000 entrées, 850 000 absentes = 0 octet
tense   : HashMap<u32, u8> { 3 → PAST, 88 → FUTURE }
```

Un événement neutre (présent, affirmatif, non modal) n'apparaît dans **aucune**
colonne. Lire la colonne = l'index « quels événements sont niés ? », gratuit.

C'est la même forme que `events: HashSet<u32>` de l'étape 3 (B3.1). Tout ce qui
suit est « une colonne de plus ».

---

## B4.1 — Les colonnes de portée

**Ce que ça change dans le code.**

```rust
// sur les événements (D2) — dans Memory :
negated:  HashSet<u32>,
tense:    HashMap<u32, u8>,      // 0 présent (défaut, jamais stocké), 1 passé, 2 futur
modality: HashMap<u32, u8>,      // 0 fait (défaut), 1 possible (can/may), 2 obligatoire (must), 3 souhaitable (should)
aspect:   HashMap<u32, u8>,      // 0 général (défaut), 1 en cours
// sur les arêtes de rôle (D2 : la quantification porte sur un argument) :
quantifier: HashMap<(u32, u8, u32), u8>,   // (source, rôle, cible) → 0 aucun (défaut), 1 all, 2 some, 3 no, 4 most
```

Fonctions : `set_negated(e, bool)`, `is_negated(e)`, `set_tense(e, u8)`, `tense(e) -> u8`
(rend le défaut si absent), idem modality/aspect ; `set_quantifier(s, role, t, u8)`,
`quantifier(s, role, t)`. **Écrire le défaut = retirer l'entrée** (`remove`), jamais
insérer un 0. Les listes : `negated_events() -> Vec<u32>`, etc.

`Snapshot` : chaque colonne devient deux `Vec` parallèles (ids, valeurs) — ou un
`Vec<(u32, u8)>`.

**Validation — `tests/scope.rs` :**
- **T4.1** *No dog can fly* : `e = event("fly", [("agent","dog")])`, `set_negated(e, true)`,
  `set_modality(e, POSSIBLE)`, `set_quantifier("dog", agent, e, NO)` → `is_negated(e)`,
  `modality(e) == POSSIBLE`, `quantifier(...) == NO` ; et « les chiens volent-ils ? » =
  un événement `fly` premier plan, **non nié**, agent `dog` → **aucun**.
- **T4.2** *Robert can swim* : `modality == POSSIBLE`, `!is_negated`.
- **T4.3** *All cats hunt* vs *Some cats hunt* : **deux quantifications sur deux événements distincts** — donc, décision D1bis à appliquer : `🔸` la quantification fait partie du squelette ? **Non** (D2 : elle est sur l'arête). Alors même squelette, même événement, et les deux lectures se **contredisent** sur la même arête. **À trancher ici, en codant** : soit le squelette inclut les traits de vérité (négation, modalité, quantification — D1bis dit oui pour négation/modalité), soit la quantification devient un histogramme (B4.2). Écris le test dans les deux sens, choisis, note D27.
- **T4.4** *Rome was the capital* : `tense == PAST` ; `tense(e_neutre) == PRESENT` et `e_neutre` **absent** de la colonne.
- **T4.5** le défaut n'est pas stocké : après `set_tense(e, PAST)` puis `set_tense(e, PRESENT)`, `tense_column_len() == 0`.
- **T4.6** persistance : `save`/`load` conservent chaque colonne.

**Piège.** Négation et quantification ne se posent **pas** au même endroit : négation
sur l'**événement**, quantification sur l'**arête de rôle** (D2).

---

## B4.2 — Les traits de surface (histogrammes)

**Ce que c'est.** Nombre, défini, flexion, degré (famille H) — les traits qui servent à
**reconstituer** la phrase. Ils s'accumulent en **histogrammes** sur l'arête ou
l'événement dédupliqué (D4) :

```
cat →agent→ eat#1    number : { plural: 10, singular: 3 }
```

**Ce que ça change dans le code.**
- `surface: HashMap<(u32, u8), HashMap<u8, u32>>` — clé (événement ou arête, trait),
  valeur = histogramme (catégorie → compte). Un `enum Trait { Number, Definite, Inflection, Degree }` en `u8`.
- `add_surface(target, trait, category)` (+1), `surface(target, trait) -> Option<&HashMap<u8,u32>>`.

**Validation :**
- **T4.7** 10× `cats run` et 3× `cat runs` → `surface(cat→run, Number)` = `{plural: 10, singular: 3}`.
- **T4.8** un chemin toujours neutre ne porte **aucun** histogramme (`surface(...)` = `None`).

**Piège.** On perd la **corrélation** entre traits (marges, pas la loi jointe). Ne
cherche pas à la garder.

---

## B4.3 — Le timecode `🔸`

**Ce que c'est.** Chaque arête sait **quand** elle a été vue pour la première et la
dernière fois. `⬜` SPECS-GLOBALES §5 #8 : date par incrément (lourd) ou agrégée par
arête (léger). **Proposition : agrégée** — `seen: HashMap<(u32,u8,u32), (u32, u32)>`
(premier, dernier), où la date est un `u32` = jours depuis 2000-01-01.

**Ce que ça change dans le code.** `accumulate_role_at(s, role, t, w, day: u32)` ; les
versions sans date n'écrivent **rien** dans `seen` (le défaut = « date inconnue », non
stocké). `seen(s, role, t) -> Option<(u32, u32)>`. Lecture pondérée : `weight_recent(s,
role, t, now, half_life_days) -> Option<f32>` = compte × 2^(−(now − dernier)/demi-vie)
— un **score calculé** (`f32`) ; le compte stocké reste entier.

**Validation :**
- **T4.9** deux arêtes contradictoires (`pluto is_a planet` jour 1000 poids 50 000 ;
  `pluto is_a planet` **nié** jour 9000 poids 200) → `weight_recent` au jour 9100
  avec demi-vie 365 classe la récente au-dessus ; l'ancienne reste lisible avec sa date.

**Piège.** **Jamais** d'horloge dans le code de stockage : la date est un paramètre.
Sinon les tests ne sont pas reproductibles.

---

## B4.4 — La provenance `🔸`

**Ce que c'est.** D'où vient un lien. Au minimum un **id de document**, interné dans
une table `sources: Symbols` (même principe que les notions — un chemin de fichier
répété un million de fois coûterait un million de `String`).

**Ce que ça change dans le code.** `provenance: HashMap<(u32,u8,u32), Vec<u32>>` (ids
de documents) ; `accumulate_role_from(s, role, t, w, doc: &str)` ; `provenance(s, role,
t) -> Vec<&str>`. `⬜` §5 #8 : une source par arête ou une liste — **liste**, bornée
(garder les N premières, N = 8), sinon `cat eat mouse` vu 100 000 fois porte 100 000
ids.

**Validation :**
- **T4.10** lire une arête → remonter à ses documents ; 20 documents pour la même arête → 8 conservés.

---

## B4.5 — Les quantités et les comparatifs (D23)

**Ce que c'est.** *« A lynx weighs 20 kg »* : une **valeur numérique** sur un lien. Décision
D23 : la cible est le **nœud-unité** (`kg`), la valeur est dans une colonne creuse sur
l'arête — tout lien garde une cible, et `to_text` la montre : `  --weight--> kg 20`.

```
lynx    →weight→ kg     quantity[(lynx, weight, kg)]    = 20.0
cheetah →weight→ kg     quantity[(cheetah, weight, kg)] = 50.0
cheetah →speed→  km_h   quantity[(cheetah, speed, km_h)] = 110.0
```

**Ce que ça change dans le code.**
- `Memory` : `quantity: HashMap<(NodeId, RoleId, NodeId), f32>` — (source, rôle, cible-unité) → valeur.
- `Takalaya` : `accumulate_quantity(source: &str, role: &str, unit: &str, value: f32)` — crée le lien (poids +1, comme une
  arête ordinaire) **et** écrit la valeur ; si la valeur existe déjà, **moyenne
  pondérée** par le poids du lien (`🔸` : 20 kg vu 3 fois et 25 kg vu 1 fois → 21,25 ;
  à confirmer — l'alternative est un histogramme comme B4.2).
- `quantity(s, role) -> Option<(f32, &str)>` — la valeur et le nom de l'unité.
- `Snapshot` : trois `Vec` (clés aplaties, valeurs).

**Les comparatifs** (catalogue C7, *« dogs are faster than cats »*) ne demandent **rien de
nouveau** : un événement (B2.2) avec trois rôles réservés, internés dans `new()` :
`compare#1 { is_a faster, greater dog, lesser cat, axis speed }`. C'est ce que
`Compare` (étape 5, B5.4) lit quand il n'y a pas de quantité.

**Validation :**
- **T4.11** `accumulate_quantity("lynx", "weight", "kg", 20.0)` → `quantity("lynx", "weight")`
  = `(20.0, "kg")` ; `weight("lynx", "kg")` = `Some(1)` (le lien existe, compte 1) ; `links("lynx")`
  contient `kg`.
- **T4.12** deux valeurs → la moyenne pondérée (ou l'histogramme, selon la décision) ;
  une arête sans quantité n'a **rien** dans la colonne.
- **T4.13** `save`/`load` conservent les valeurs ; `to_text` montre `--weight--> kg 20`.

## B4.6 — La surface d'un événement (D25)

**Ce que c'est.** Le **texte** (ou le **fragment de code**) qui accompagnait un
événement dans le corpus — ce que la génération (SPEC 3.6.1) recolle :

```
open#12 →surface→ « let f = File::open(path)?; »                provenance : doc std
```

**Ce que ça change dans le code.**
- `Memory` : `surface_text: HashMap<NodeId, String>` — événement → chaîne (une seule par événement ;
  `🔸` si deux phrases donnent le même squelette avec deux surfaces, garder la
  **première** — la provenance B4.4 garde les autres documents).
- `Takalaya` : `set_surface(event: u32, &str)`, `surface_text(event) -> Option<&str>` — délégation directe (l'événement se désigne déjà par id).
- `Snapshot` : deux `Vec` (ids, chaînes). **Coût** : à l'échelle, c'est la plus grosse
  colonne (des Mo de texte) ; elle est creuse — seuls les événements dont l'ingestion
  a demandé la surface en portent une.

**Validation :**
- **T4.14** `set_surface(e, "fd = open(...)")` → relu identique après `save`/`load` ;
  un événement sans surface → `None`, rien dans le `Snapshot`.

**Piège.** La surface est de l'**opaque** pour takalaya : il ne la parse pas, ne la
découpe pas, n'y cherche rien. L'unification des fragments (3.6.2) est Cortex.

---

## Fin d'étape

- [ ] tests `scope` verts ; étapes 1–3 toujours vertes ; commit + push.
- [ ] `SPECS-A-CADRER.md` : D27 (quantification et squelette), D28 (timecode agrégé),
      D29 (provenance bornée), et confirmer D23 (moyenne vs histogramme) / D25 (première surface).

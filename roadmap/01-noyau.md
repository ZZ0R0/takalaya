# ÉTAPE 1 — Le noyau lisible et éditable

**Objectif :** notions + liens d'association pondérés, lecture, écriture, édition,
proximité, persistance, texte lisible. La thèse en miniature : *on modifie un poids, la
sortie change.*

## B0 — Poser la base propre (avant B1/B2)

`⚠️` **Ton `src/` actuel est un banc d'essai, pas la base des briques.** `main.rs` +
`generator.rs` + `perfmeter.rs` = un benchmark ; `ingestor.rs` / `database.rs` portent
déjà un `role` (étape 2, en avance) et `ingest` fait `push` au lieu d'accumuler ;
`explorer.rs` / `storage.rs` sont morts. **Avant B2, remets la base d'aplomb :**

1. **`ingestor.rs` est déjà ta brique B2** (l'adjacence `Vec<Vec<…>>`). On l'**édite**, on
   ne la remplace pas : **retirer le `role`** (étape 1 = duet, `../MODELE.md` §2.1) et
   **changer `ingest` (qui fait `push`) en accumulation** (somme sur `(source, cible)`).
   Forme interne au choix : `Vec<Vec<(u32, f32)>>` + scan, ou `Vec<HashMap<u32, f32>>`
   (accumulation en O(1), zéro doublon stocké).
2. **`database.rs` est déjà ta brique B4** (la CSR). Elle est **couplée** : `digest` lit la
   structure de l'ingestor (ligne `for &(target, role, weight)`). Dès que tu retires le
   `role` de l'ingestor, retire la colonne `roles` ici aussi (et, quand tu feras vraiment
   B4, trie les voisins par poids — la CSR actuelle ne trie pas).
3. **Parquer/supprimer le benchmark** (`generator`, `perfmeter`, le `main` de mesure) et
   les morts (`explorer.rs`, `storage.rs`) — c'est eux qui couplent ton code au `role` et
   au `push`.
4. `main.rs` redevient un point d'entrée minimal, pas un benchmark.

Tant que ce n'est pas fait, « faire B2 » n'a aucun bon endroit où atterrir — **c'est
l'étape zéro.**

**Rappel de forme (`../MODELE.md`) :** à l'étape 1, une arête est un **duet**
`(cible, poids)`, **sans rôle**. Le rôle arrive à l'étape 2, l'événement aux étapes 3–4,
en ajoutant une colonne / des nœuds, jamais en refondant.

---

**Le détail des briques suit plus bas** (fusionné depuis l'ex-`PLAN-CONSTRUCTION`) — **B1** (symboles),
**B2** (adjacence mutable), **B3** (édition), **B4** (CSR), **B5** (proximité),
**B6** (persistance), **B7** (texte lisible), **B8** (assemblage + PyO3). Validation :
les **21 tests** de `tests/SPECS-TESTS.md` (T1.1–T1.21).

**Un seul amendement issu du cadrage récent — la brique B6 (persistance).** Le cours 3
et le plan disaient « un fichier binaire, octets bruts ». La décision est maintenant
**rkyv** (SPECS-GLOBALES §4.7, décidé en cadrage). Concrètement pour B6 :

- **Ce qui change :** au lieu d'écrire toi-même les octets du CSR + de la table de
  symboles, tu dérives `#[derive(Archive, Serialize, Deserialize)]` sur la structure
  `Base` et tu appelles `rkyv::to_bytes` / `rkyv::from_bytes` (cours `libraries/01-rkyv`).
- **Ce qui ne change pas :** T1.11 et T1.21 restent les tests (aller-retour identique au
  bit près, 100 000 notions en quelques secondes).
- **Pourquoi rkyv et pas les octets bruts :** la base n'est pas que du CSR plat — elle
  aura bientôt des colonnes creuses (étape 4), des histogrammes, des étiquettes. rkyv
  sérialise tout le composite d'un `derive` ; et surtout `from_bytes` rend des structures
  **modifiables**, ce dont la consolidation (étape 8) a besoin. `access` (zéro-copie)
  reste disponible pour la lecture pure. mmap est reporté (étape 8, D10).

> **Ne bloque pas l'étape 1 là-dessus.** Si tu as déjà les octets bruts qui marchent,
> garde-les pour valider les 21 tests, et bascule sur rkyv à froid — c'est un
> remplacement de B6 seul, le reste ne bouge pas.

---



---

# TAKALAYA — plan de construction (étape 1, le socle)

> Construction **bottom-up** : on bâtit les briques de base, chacune **testée en
> isolation** avant la suivante, puis on assemble. Aucune brique n'est « creuse » —
> chacune est du code réel avec un exercice de validation chiffré.
>
> **Deux niveaux de test :**
> - **par brique** : tests unitaires Rust (`cargo test`), écrits par toi à partir
>   des exercices ci-dessous. Une brique n'est finie que si ses tests passent.
> - **à l'assemblage** : les 21 tests Python de `tests/SPECS-TESTS.md`, sur l'API
>   complète.
>
> Ce document couvre l'**étape 1** (notions + associations pondérées). Les briques
> des étapes 2+ (rôles, portée, réification) sont esquissées en fin.

---

## Le graphe de dépendances

```
B1  table de symboles
     │
B2  adjacence mutable (ingestion)
     ├──────────────┐
B3  édition      B4  compaction CSR (lecture)
                     ├──────────┬───────────┐
                  B5 proximité  B6 persistance  B7 texte lisible
                                     │
B8  assemblage : Base + wrapper Python + 21 tests
```

Chaque brique ne dépend que de ce qui est au-dessus d'elle. Tu peux en développer
plusieurs en parallèle une fois B2 posée (B3, B4 sont indépendantes ; B5, B6, B7
le sont entre elles).

---

## B1 — La table de symboles

**Ce que c'est :** la traduction `chaîne ↔ entier` (cours 1 §4). Le reste du
système ne manipule que des entiers ; les noms vivent ici seuls.

**Dépend de :** rien. Première brique, testable immédiatement.

**Exercices de validation :**
- `intern("math")` rend un id ; `intern("math")` une seconde fois rend **le même**.
- `intern("science")` rend un id **différent**.
- les ids sont **contigus à partir de 0** : premier symbole → 0, deuxième → 1.
- `nom(0)` rend `"math"` (aller-retour).
- interner 10 000 chaînes distinctes → 10 000 ids distincts, `taille() == 10000`.
- `nom(id_inexistant)` : décide (erreur ou None) et teste.

**Piège :** ne jamais réutiliser un id après suppression en V1 (pas de
suppression de symbole pour l'instant — ça simplifie).

---

## B2 — L'adjacence mutable (forme d'ingestion)

**Ce que c'est :** stocker les liens pendant qu'on construit, de façon extensible
(cours 1 §3.1). Une liste de voisins pondérés par notion.

**Dépend de :** B1 (les notions sont des ids).

**Ce qu'elle expose (conceptuel) :** accumuler un lien, lire les voisins bruts
d'une notion.

**Exercices de validation :**
- accumuler `(math, science, 2.0)` → les voisins de `math` contiennent
  `(science, 2.0)`.
- accumuler `(math, science, 3.0)` par-dessus → poids **5.0** (accumulation,
  sémantique T1.1).
- accumuler `(math, calcul, 1.0)` → `math` a maintenant **deux** voisins.
- voisins d'une notion jamais vue → **vide**, pas d'erreur (T1.7).
- 100 000 notions × 20 liens s'accumulent sans ralentissement anormal (prépare
  T1.18).

**Piège :** décide dès maintenant si l'association est stockée **dans un seul
sens** (`math→science`) ou **les deux** (`math→science` ET `science→math`). Pour
l'étape 1 (association symétrique), stocker **les deux sens** simplifie la
proximité B5 — sinon B5 aura besoin d'un index inversé séparé. Ce choix se teste :
après `(math, science, 2.0)`, `science` a-t-il `math` dans ses voisins ?

---

## B3 — L'édition

**Ce que c'est :** modifier et corriger, distinct de l'accumulation. **Porte la
thèse.**

**Dépend de :** B2.

**Exercices de validation :**
- `remplacer(math, science, 0.0)` sur un lien à 5.0 → poids **0.0 exact** (T1.2).
- remplacer puis accumuler : `remplacer(a,b,10)` puis `accumuler(a,b,1)` → **11.0**
  (T1.3).
- **lien réflexif** `(math, math, 1.0)` → rejeté ou ignoré, jamais stocké (T1.14).
- **notion vide** `("", science, 1.0)` → rejetée (T1.13).
- **poids négatif** → décide (rejet ou accepté) et teste ton choix (T1.16).
- modifier un lien **inexistant** → décide (crée ou échoue proprement) et teste
  (T1.15).

**Piège :** ces cas sont les erreurs silencieuses. Chaque décision non testée est
un bug futur invisible.

---

## B4 — La compaction CSR

**Ce que c'est :** figer l'adjacence mutable en trois tableaux plats contigus
(cours 1 §3.2), pour la lecture rapide. `debuts`, `voisins`, `poids`.

**Dépend de :** B2.

**Ce qu'elle expose :** lire les voisins d'une notion en **une tranche contiguë**,
**triés par poids décroissant**.

**Exercices de validation :**
- construire `math → {science: 2.0, calcul: 3.0, physique: 1.0}` en adjacence,
  compacter, lire les voisins de `math` → exactement
  `[(calcul, 3.0), (science, 2.0), (physique, 1.0)]` (triés décroissant, T1.6).
- la lecture après compaction rend **exactement** les mêmes liens que l'adjacence
  avant (aucune perte, aucun doublon).
- les voisins d'une notion forment une **plage contiguë** dans `voisins`
  (`debuts[i]..debuts[i+1]`) — testable en vérifiant que `debuts` est croissant et
  que sa dernière valeur == longueur de `voisins`.
- notion sans lien → plage **vide** (`debuts[i] == debuts[i+1]`).

**Piège :** le tri par poids se fait **à la compaction**, une fois. Ne pas trier à
chaque lecture.

---

## B5 — La proximité (voisinage commun)

**Ce que c'est :** deux notions proches si elles pointent vers les mêmes voisins
(cours 2 §5). Intersection pondérée.

**Dépend de :** B4 (et du choix de stockage de B2 — voir son piège).

**Exercice de validation — le cas calculable exact (T1.8) :**
```
math      → {science: 2.0, calcul: 3.0}
physique  → {science: 4.0, calcul: 1.0}
histoire  → {guerre: 5.0}
```
`proches(math)` doit rendre :
- `physique`, score = `2.0×4.0 + 3.0×1.0` = **11.0** ;
- **pas** `histoire` (aucun voisin commun) ;
- **pas** `math` lui-même.

Puis `proches(math, k=1)` → **un seul** résultat, le meilleur (T1.9).

**Piège :** l'algorithme du cours 2 § 5.2 a besoin, pour chaque voisin de `math`,
de **qui d'autre pointe vers ce voisin**. Si tu as stocké les deux sens (B2), c'est
la table sortante du voisin. Sinon, il te faut l'index inversé. Vérifie que ton
choix B2 rend B5 possible **sans scanner tout le graphe**.

---

## B6 — La persistance (aller-retour)

**Ce que c'est :** écrire le CSR en octets, le relire dans une base neuve
(cours 3 §2). Niveau 0 : un fichier, tout ou rien.

**Dépend de :** B4.

**Exercices de validation :**
- base de ~10 notions, ~30 liens → écrire, créer une base **neuve** en relisant →
  **identique** au bit près (comparer les voisins de chaque notion, T1.11).
- inclut la table de symboles : les **noms** survivent, pas seulement les ids.
- à l'échelle : 100 000 notions → écriture et relecture en **quelques secondes**,
  base identique (T1.21).

**Piège :** un id n'a de sens qu'avec sa table de symboles. Sérialise **les deux
ensemble**, sinon la base relue est un tas d'entiers sans noms.

---

## B7 — La forme texte lisible

**Ce que c'est :** l'export humain (cours 3 §3.3). **Porte la thèse.**

**Dépend de :** B4.

**Exercice de validation :**
- `math → {science: 2.0, calcul: 3.0}` produit un texte qui contient `math`,
  `science`, `calcul` et leurs poids, **ordonnés par poids décroissant** (T1.12).
- un humain doit pouvoir lire une notion et ses liens sans outil.

**Piège :** c'est une **sortie**, pas un format de rechargement (le rechargement,
c'est B6 en binaire). Ne mélange pas les deux rôles.

---

## B8 — L'assemblage

**Ce que c'est :** la structure `Base` qui réunit B1–B7 derrière une API, exposée
à Python par PyO3, plus le wrapper Python et les 21 tests.

**Dépend de :** tout.

**Exercices de validation :**
- les **21 tests** de `tests/SPECS-TESTS.md` passent. Ton lanceur affiche
  `21/21 — étape 1 validée`.
- l'API expose au minimum : accumuler, remplacer, poids, liens, proches, compter,
  écrire, relire, texte. Les noms sont à toi ; la sémantique est dans les specs.
- le cycle complet marche : ingérer → compacter → interroger → éditer → écrire →
  relire → réinterroger.

**Piège :** ne câble PyO3 qu'**à la fin**, une fois B1–B7 verts en Rust. Débugger à
travers la frontière Python/Rust est pénible ; débugger en Rust pur est simple.

---

## L'ordre de travail recommandé

1. **B1** seule, `cargo test` vert.
2. **B2** dessus, `cargo test` vert (dont l'accumulation).
3. **B3 et B4 en parallèle** (indépendantes), chacune `cargo test` vert.
4. **B5, B6, B7** dessus (indépendantes entre elles).
5. **B8** : assemblage, PyO3, wrapper, les 21 tests Python.

À chaque brique, **tu écris les tests Rust à partir des exercices ci-dessus** — tu
possèdes le code, tu possèdes les tests unitaires. Moi je fournis (si tu veux) le
harnais Python final des 21 tests, ou juste leurs specs comme déjà fait.

---

## Ce qui vient après (aperçu des briques d'étapes 2+)

Pour concevoir l'étape 1 sans te fermer de portes :

| Étape | Nouvelles briques | S'appuie sur |
|---|---|---|
| **2 — rôles** | le lien porte un rôle (u8) ; **index inversé** notion→événements ; le nœud-événement | B4 étendu (une colonne `roles` en plus des `poids`) |
| **3 — portée** | colonnes creuses (négation, temps, modalité) ; le défaut non stocké | une nouvelle famille de structures, en parallèle du CSR |
| **4 — réification** | un id de cible peut désigner un événement, pas qu'une notion | B1 étendu (l'espace d'ids inclut les événements) |
| **5 — parcours** | diffusion, marche dirigée | B4 (lecture rapide des voisins) |
| **6 — échelle** | mmap ; calques de portée | B6 étendu |

**La graine à planter dès l'étape 1** (rappel D8) : un nœud est un **entier**,
jamais couplé à son texte. C'est ce qui permet à l'étape 4 de faire pointer un lien
vers un événement aussi naturellement que vers une notion — même espace d'ids.

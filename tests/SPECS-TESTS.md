# TAKALAYA — spécifications de tests

> **Rôle de ce document :** il définit *quoi* tester, pas *comment*. Chaque test
> est un comportement observable avec un critère de réussite chiffré. Tu écris le
> code testé (Rust) **et** les tests (dans le langage/framework de ton choix) ; ce
> document garantit que ta validation est complète — si tous les tests d'une étape
> passent, l'étape est validée.
>
> **Il définit aussi le contrat comportemental** : les capacités listées sont ce
> que l'API doit offrir. Les **noms** de fonctions sont à toi ; la **sémantique**
> est ici.

**Convention :** `T<étape>.<numéro>`. Un test = un comportement isolé. Les valeurs
sont concrètes et calculables, jamais « environ ».

> **Mise à jour du 29 août 2026.** Les tests de l'étape 1 **existent en code** :
> `code/tests/takalaya.rs` (24 tests Rust, un par comportement ci-dessous, plus trois
> « bis »). Ce document reste la **sémantique** ; le code est le **contrat**. Les
> décisions « décide et teste » des cas limites (T1.14 à T1.17) sont maintenant
> **tranchées** — `SPECS-A-CADRER.md` partie 6, D11 à D20 — et le test code la décision.
> Les noms de l'API sont fixés (D20) : `accumulate`, `replace`, `weight`, `links`,
> `closest`, `notion_count`, `link_count`, `to_text`, `save`, `load`.
>
> Correspondance : `T1.6` → `t1_06_links_sorted_by_weight_desc`, etc. — le numéro est
> le préfixe du nom du test, `cargo test --test takalaya t1_06` lance celui-là. Ils visent la façade `Takalaya` (D33), jamais `Memory` directement.

---

# Étape 1 — Le noyau lisible et éditable

**Objet testé :** notions + liens d'association pondérés (pas encore de rôles).
Lecture, écriture, édition, proximité, persistance.

**Vocabulaire fixé pour les tests :**
- une **notion** est désignée par une chaîne (`"math"`). En interne tu l'internes
  en entier (cours 1), mais l'API de test parle en chaînes.
- un **lien** va d'une notion source vers une notion cible, avec un **compte**
  (`u32`, D38) : le nombre de fois où il a été vu. Les scores **calculés** (proximité)
  sont des `f32` ; le seul flottant porté par une arête est le cache `Edge.pmi`
  (D38.5), recalculé par sommeil et absent du fichier canonique.

## 1. Les deux sémantiques d'écriture

Le système doit distinguer **deux** opérations d'écriture. C'est structurant, à
tester en premier.

### T1.1 — Accumuler (ingestion)
- **Setup :** base vide.
- **Action :** accumuler `(math, science, 2)`, puis accumuler `(math, science, 3)`.
- **Attendu :** le compte du lien `math → science` vaut **5** (les apports
  s'additionnent). C'est le comportement d'ingestion : lire N fois accumule.

### T1.2 — Remplacer (édition)
- **Setup :** base avec `math → science = 5`.
- **Action :** remplacer `(math, science, 0)`.
- **Attendu :** le compte vaut **0** exactement. C'est l'édition : on corrige, on
  n'ajoute pas. **C'est la thèse — on modifie, la valeur change.**

### T1.3 — Les deux ne se confondent pas
- **Setup :** base vide.
- **Action :** accumuler `(a, b, 1)`, remplacer `(a, b, 10)`, accumuler `(a, b, 1)`.
- **Attendu :** compte final **11**. (1 → remplacé par 10 → +1.)

## 2. Lecture

### T1.4 — Lire le poids d'un lien existant
- **Setup :** `math → science = 5`.
- **Action :** demander le compte de `(math, science)`.
- **Attendu :** `Some(5)`.

### T1.5 — Lire un lien inexistant ne lève pas d'erreur
- **Setup :** base vide.
- **Action :** demander le poids de `(math, science)`.
- **Attendu :** une **absence** explicite (`None`), **pas** une erreur, **pas** `Some(0)`
  (0 est un poids valide distinct de « n'existe pas »). Trois cas dans le test : base
  vide ; les deux notions existent sans ce lien ; le lien existe **dans l'autre sens**
  seulement (lien dirigé, D11).

### T1.6 — Lister les liens d'une notion, triés
- **Setup :** `math → {science: 2, calcul: 3, physique: 1}`.
- **Action :** lister les liens de `math`.
- **Attendu :** exactement trois liens, **triés par compte décroissant** :
  `[(calcul, 3), (science, 2), (physique, 1)]`. C'est la lecture humaine —
  l'ordre compte pour la lisibilité.

### T1.7 — Lister les liens d'une notion sans lien
- **Setup :** base vide.
- **Action :** lister les liens de `math`.
- **Attendu :** liste **vide**, pas d'erreur.

## 3. Proximité (voisinage commun)

> **Sémantique (révisée le 30 août 2026, D21) :** deux notions sont proches si elles
> pointent vers les **mêmes voisins**. Chaque voisin commun `v` est un chemin
> `a → v ← b` de deux liens, combiné **en série** par l'harmonique
> `1/(1/w(a→v) + 1/w(b→v))` ; les voisins communs s'**additionnent** (parallèle).
> SPEC-ARCHITECTURE 5.6.9.2. Un lien à poids 0 ne contribue rien.

### T1.8 — Proximité calculable exactement
- **Setup :**
  ```
  math      → {science: 2, calcul: 3}
  physique  → {science: 4, calcul: 1}
  histoire  → {guerre: 5}
  ```
- **Action :** chercher les notions proches de `math`.
- **Attendu :**
  - `physique` présent, score = `1/(1/2+1/4) + 1/(1/3+1/1)` = 1,333 + 0,75 = **2,083**
    (voisins communs science et calcul) ;
  - `histoire` **absent** (aucun voisin commun) ;
  - `math` **absent** de ses propres résultats (une notion n'est pas proche
    d'elle-même dans ce sens).

### T1.9 — Limiter le nombre de résultats
- **Setup :** `a` → 100 voisins (compte 1) ; 50 notions `o_i` partagent chacune deux
  voisins avec `a`, compte `i+1` → score(`o_i`) = `2(i+1)/(i+2)`.
- **Action :** `closests(a)` — pas de `k` (amendé le 04/09, choix utilisateur).
- **Attendu :** **les 50** candidats, triés décroissant ; les 10 premiers exacts
  (`o49` à 1,961 … `o40` à 1,905) ; la troncature est un geste de l'**appelant**
  (`take(k)`/`truncate(k)` sur le Vec — le curseur `largeur` de l'étape 5).

## 4. Comptage

### T1.10 — Compter les notions et les liens
- **Setup :** `math → science`, `math → calcul`, `physique → science`.
- **Action :** demander le nombre de notions et de liens.
- **Attendu :** **4 notions** (`math`, `science`, `calcul`, `physique` — les cibles
  comptent comme notions, pas seulement les sources) et **3 liens**. Ré-accumuler
  `(math, science, 1)` ne change ni l'un ni l'autre.

## 5. Persistance (aller-retour)

### T1.11 — Écrire puis relire donne une base identique
- **Setup :** une base avec ~10 notions et ~30 liens de comptes variés.
- **Action :** écrire dans un fichier, créer une **nouvelle** base en relisant ce
  fichier.
- **Attendu :** la nouvelle base est **identique** — mêmes notions, mêmes liens,
  mêmes comptes au bit près. Vérifier en comparant les liens de chaque notion.

### T1.12 — Le fichier lisible reflète le contenu
- **Setup :** `math → {science: 2, calcul: 3}`.
- **Action :** produire la forme **texte lisible**.
- **Attendu :** le texte contient `math`, `science`, `calcul` et leurs comptes,
  ordonnés par compte décroissant. *(C'est la thèse : un humain ouvre le fichier et
  lit le savoir.)*

## 6. Cas limites (les pièges)

Ces tests attrapent les erreurs silencieuses. Chacun est un piège réel.

### T1.13 — Notion vide rejetée
- **Action :** accumuler `("", "science", 1)`.
- **Attendu :** `Err(TakalayaError::Symbol(SymbolError::EmptyName))` — porté par
  `Symbols::intern` (D33). Jamais une notion vide créée ; aucun lien créé (D37).

### T1.14 — Lien réflexif
- **Action :** accumuler `(math, math, 1)`.
- **Attendu :** **rejeté** — `Err(TakalayaError::Memory(MemoryError::Reflexive))` — porté par `Memory` (D33). Aucun **lien** créé ; le nom peut rester interné (D37). Une
  notion liée à elle-même n'apporte rien (mesuré dans Cortex : 39 683 liens réflexifs
  de bruit).

### T1.15 — Modifier un lien inexistant
- **Setup :** base vide.
- **Action :** remplacer `(math, science, 5)`.
- **Attendu :** **le lien est créé** à 5, avec ses deux notions (D14). `replace`
  est l'édition humaine : ce qu'on écrit existe.

### T1.16 — Zéro est un compte valide ; le négatif ne compile pas
- **Action :** accumuler `(math, calcul, 0)` ; remplacer un lien existant par `0`.
- **Attendu :** le lien existe à 0 (`Some(0)`, distinct de `None`) et reste visible
  dans `links`/le texte — l'humain « coupe » sans supprimer. Le poids négatif et NaN
  n'ont **pas de test : le compte est un `u32`**, ils ne compilent pas (D38 — le type
  remplace le check).

### T1.17 — Unicode et casse
- **Action :** accumuler `(mémoire, entrée, 1)` et `(café, thé, 1)`.
- **Attendu :** les accents sont préservés, `mémoire` ≠ `memoire`, **`Math` ≠ `math`**
  — takalaya ne normalise rien (D16) ; c'est l'ingestion Cortex qui normalise avant.

## 7. Performance (l'exercice de validation de l'étape)

Reprend l'exercice de la roadmap. Seuils indicatifs, à ajuster selon ta machine,
mais l'**ordre de grandeur** doit tenir.

Ces quatre tests sont marqués `#[ignore]` : `cargo test --release --test takalaya -- --ignored`.
Mesures de référence sur cette machine (100 000 notions × 20 liens) : ingestion 1,1 s ;
`links` 1,4 µs ; `closest` 0,8 ms ; `save` 0,11 s, `load` 0,42 s.

### T1.18 — Charger 100 000 notions
- **Action :** ingérer 100 000 notions, chacune avec ~20 liens (≈ 2 M liens).
- **Attendu :** termine en **quelques secondes**, pas minutes. Mémoire raisonnable.

### T1.19 — Lecture instantanée
- **Setup :** la base de 100 000 notions.
- **Action :** lister les liens d'une notion, 1 000 fois sur des notions au hasard.
- **Attendu :** **moins d'une milliseconde** par lecture en moyenne (le CSR rend
  ça immédiat — cours 1).

### T1.20 — Proximité rapide
- **Setup :** la base de 100 000 notions.
- **Action :** chercher les proches d'une notion fréquente.
- **Attendu :** **moins de quelques millisecondes**.

### T1.21 — Persistance rapide
- **Action :** écrire la base de 100 000 notions, la relire dans une base neuve.
- **Attendu :** écriture et relecture en **quelques secondes**, base identique
  (comme T1.11 mais à l'échelle).

---

## Critère de validation de l'étape 1

**Les 24 tests passent** — `cargo test --test takalaya` : 20 passés ; puis
`cargo test --release --test takalaya -- --ignored` : 4 passés. Tant qu'un seul échoue,
l'étape n'est pas franchie.

Deux tests portent la thèse et ne doivent **jamais** être rouges : **T1.2**
(on modifie, la valeur change) et **T1.12** (le fichier est lisible par un humain).

---

# Étapes 2 à 10 — spécifiées dans la roadmap

Les tests des étapes suivantes (`T2.x` … `T10.x`) sont écrits **dans chaque fichier de
`roadmap/`**, brique par brique, avec leurs valeurs. Ils seront codés dans
`code/tests/` (un fichier par étape) au moment d'attaquer
l'étape. Aperçu :

| Étape | Ce que les tests vérifieront |
|---|---|
| **2 — rôles + événement** | un lien porte un rôle ; somme des rôles = association ; dédup par squelette (passif = actif) |
| **3 — réification + détours** | une croyance n'est pas un fait de premier plan ; récursion ; cycles refusés |
| **4 — portée + traces** | les six inversions ; colonnes creuses, défaut non stocké ; quantités ; surface |
| **5 — parcours** | chemins partiels, score harmonique série/parallèle ; table des motifs ; compare ; plan |
| **7 — aspect** | filtre par calque d'aspect ; voisins phonétiques |
| **8 — calques + échelle** | le pli adds/sets (SPEC 5.11.3) ; gel par le type ; consolidation ≡ vue ; bascule sans blocage ; cache archivé mmap |
| **9 — export** | voisinage borné ; trace ordonnée avec motif et score |
| **10 — Cortex** | les quatre démonstrations de `penser.py`, plus le rembobinage par calque |

**Contrainte de conception venue des étapes futures, à respecter dès l'étape 1 :**
un nœud est désigné par un **entier** interne, jamais couplé à son texte (permet
rôles, réification, multilingue plus tard sans refonte — cours 1, décision D8).


---

## 8. Étapes 2 à 10 — les tests, en prose (révision du 5 septembre 2026 : tous écrits et vérifiés)

Les tests exacts sont dans `roadmap/02`, `03`, `04` ; la référence est
`REALISATION-FINALE.md`. Ce qu'ils vérifient :

- **Le hash-consing** (T2.x) : même squelette deux fois → même id, `count` 2 ; l'ordre des
  parties ne compte pas ; `chat{bleu}` ≠ `chat` ; `pleuvoir{}` ≠ `pleuvoir` ; un composé
  nié ≠ son affirmatif ; `skeleton_of(find(sk)) == sk`.
- **La projection** (T2.x) : après `courir{agent: chat{bleu}}`, `weight_role("chat",
  "agent", "courir") == Some(1)` **et** idem pour le groupe ; les marges suivent.
- **Les occurrences et la subsomption** (T2.x, T3.x) : `matching` à 2 parties trouve le
  composé à 5 ; « chat » trouve « chat bleu » ; les parties interdites excluent le nié.
- **La réification** (T3.x) : un événement enchâssé n'est pas de premier plan (aucune
  occurrence en tant que partie) ; trois niveaux ; **les cycles sont impossibles par
  construction** (le test montre qu'on ne peut pas les écrire).
- **Les parties de portée** (T4.x) : les six inversions du catalogue C, chacune par un
  composé distinct ; le défaut absent ; `to_text` les montre.
- **Les colonnes** (T4.x) : provenance bornée à 8, `seen`, surface par langue, `numeric`,
  tout conservé par `save`/`load`.
- **Le contrat de l'étape 1** reste vert sans modification à chaque étape.

- **Le parcours** (T5.x, `walk.rs`) : la série (∞ au départ), le parallèle, les curseurs,
  `Closest` par rôle, la trace, les motifs (la confiance à chaque pas), `compare` (quantités,
  puis composé de comparaison via `is_a`/`≈`), `plan` (cycle coupé), `fill` (oui / non / inconnu).
- **Les langues** (T7.x) : deux notions jusqu'au `denote` ; homonymie inter-langues ; polysémie
  ordonnée ; Levenshtein par longueur ; formes ; le son.
- **Les calques** (T8.1–T8.14) : le pli chiffré, le rembobinage, le masque, deux contextes,
  `closests` plié, le gel, le coût du pli, consolider ≡ vue, rappel versé, lecteurs sans
  attente, conflits signalés, hash-consing à la consolidation.
- **La nuit** (T8.15–T8.19) : M1 (règle plantée, rien sur le bruit), exceptions, M3 (à la
  classe près), alias (garde des 10 voisins, fusion physique), perf.
- **L'archive** (T8.12–T8.13), **l'export** (T9.x, déterminisme entre processus), **le PMI**
  (T10.7–T10.9), **Python** (T10.1–T10.3).

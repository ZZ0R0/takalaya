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

---

# Étape 1 — Le noyau lisible et éditable

**Objet testé :** notions + liens d'association pondérés (pas encore de rôles).
Lecture, écriture, édition, proximité, persistance.

**Vocabulaire fixé pour les tests :**
- une **notion** est désignée par une chaîne (`"math"`). En interne tu l'internes
  en entier (cours 1), mais l'API de test parle en chaînes.
- un **lien** va d'une notion source vers une notion cible, avec un **poids**
  flottant positif.

## 1. Les deux sémantiques d'écriture

Le système doit distinguer **deux** opérations d'écriture. C'est structurant, à
tester en premier.

### T1.1 — Accumuler (ingestion)
- **Setup :** base vide.
- **Action :** accumuler `(math, science, 2.0)`, puis accumuler `(math, science, 3.0)`.
- **Attendu :** le poids du lien `math → science` vaut **5.0** (les apports
  s'additionnent). C'est le comportement d'ingestion : lire N fois accumule.

### T1.2 — Remplacer (édition)
- **Setup :** base avec `math → science = 5.0`.
- **Action :** remplacer `(math, science, 0.0)`.
- **Attendu :** le poids vaut **0.0** exactement. C'est l'édition : on corrige, on
  n'ajoute pas. **C'est la thèse — on modifie, la valeur change.**

### T1.3 — Les deux ne se confondent pas
- **Setup :** base vide.
- **Action :** accumuler `(a, b, 1.0)`, remplacer `(a, b, 10.0)`, accumuler `(a, b, 1.0)`.
- **Attendu :** poids final **11.0**. (1 → remplacé par 10 → +1.)

## 2. Lecture

### T1.4 — Lire le poids d'un lien existant
- **Setup :** `math → science = 5.0`.
- **Action :** demander le poids de `(math, science)`.
- **Attendu :** `5.0`.

### T1.5 — Lire un lien inexistant ne lève pas d'erreur
- **Setup :** base vide.
- **Action :** demander le poids de `(math, science)`.
- **Attendu :** une **absence** explicite (None / Option vide), **pas** une erreur,
  **pas** `0.0` (0 est un poids valide distinct de « n'existe pas »).

### T1.6 — Lister les liens d'une notion, triés
- **Setup :** `math → {science: 2.0, calcul: 3.0, physique: 1.0}`.
- **Action :** lister les liens de `math`.
- **Attendu :** exactement trois liens, **triés par poids décroissant** :
  `[(calcul, 3.0), (science, 2.0), (physique, 1.0)]`. C'est la lecture humaine —
  l'ordre compte pour la lisibilité.

### T1.7 — Lister les liens d'une notion sans lien
- **Setup :** base vide.
- **Action :** lister les liens de `math`.
- **Attendu :** liste **vide**, pas d'erreur.

## 3. Proximité (voisinage commun)

> **Sémantique :** deux notions sont proches si elles pointent vers les **mêmes
> voisins**. Le score est la somme, sur les voisins communs, du **produit** des
> deux poids. (C'est l'intersection pondérée du cours 2.)

### T1.8 — Proximité calculable exactement
- **Setup :**
  ```
  math      → {science: 2.0, calcul: 3.0}
  physique  → {science: 4.0, calcul: 1.0}
  histoire  → {guerre: 5.0}
  ```
- **Action :** chercher les notions proches de `math`.
- **Attendu :**
  - `physique` présent, score = `2.0×4.0 + 3.0×1.0` = **11.0** (voisins communs
    science et calcul) ;
  - `histoire` **absent** (aucun voisin commun) ;
  - `math` **absent** de ses propres résultats (une notion n'est pas proche
    d'elle-même dans ce sens).

### T1.9 — Limiter le nombre de résultats
- **Setup :** une notion avec 100 voisins partagés répartis sur 50 autres notions.
- **Action :** demander les `k = 10` plus proches.
- **Attendu :** exactement **10** résultats, **les 10 de plus haut score**, triés
  décroissant.

## 4. Comptage

### T1.10 — Compter les notions et les liens
- **Setup :** `math → science`, `math → calcul`, `physique → science`.
- **Action :** demander le nombre de notions et de liens.
- **Attendu :** **3 notions** (`math`, `science`, `calcul`, `physique` = 4 en fait
  — vérifie ta réponse : science, calcul, math, physique = **4 notions**), et
  **3 liens**. *(Ce test vérifie aussi que les cibles sont bien comptées comme
  notions, pas seulement les sources.)*

## 5. Persistance (aller-retour)

### T1.11 — Écrire puis relire donne une base identique
- **Setup :** une base avec ~10 notions et ~30 liens de poids variés.
- **Action :** écrire dans un fichier, créer une **nouvelle** base en relisant ce
  fichier.
- **Attendu :** la nouvelle base est **identique** — mêmes notions, mêmes liens,
  mêmes poids au bit près. Vérifier en comparant les liens de chaque notion.

### T1.12 — Le fichier lisible reflète le contenu
- **Setup :** `math → {science: 2.0, calcul: 3.0}`.
- **Action :** produire la forme **texte lisible**.
- **Attendu :** le texte contient `math`, `science`, `calcul` et leurs poids,
  ordonnés par poids décroissant. *(C'est la thèse : un humain ouvre le fichier et
  lit le savoir.)*

## 6. Cas limites (les pièges)

Ces tests attrapent les erreurs silencieuses. Chacun est un piège réel.

### T1.13 — Notion vide rejetée
- **Action :** accumuler `("", "science", 1.0)`.
- **Attendu :** rejet propre (erreur explicite ou ignoré), **jamais** une notion
  vide créée.

### T1.14 — Lien réflexif
- **Action :** accumuler `(math, math, 1.0)`.
- **Attendu :** **rejeté ou ignoré** — une notion liée à elle-même n'apporte rien
  (on l'a mesuré dans Cortex : 39 683 liens réflexifs de bruit). Décide la règle,
  teste-la.

### T1.15 — Modifier un lien inexistant
- **Setup :** base vide.
- **Action :** remplacer `(math, science, 5.0)`.
- **Attendu :** décide la sémantique et teste-la — **soit** ça crée le lien,
  **soit** ça échoue proprement (retourne faux). Pas de comportement indéfini.

### T1.16 — Poids négatif
- **Action :** accumuler `(math, science, -1.0)`.
- **Attendu :** décide (rejet, ou accepté comme lien inhibiteur) et **teste ton
  choix**. Le test documente la décision.

### T1.17 — Unicode et casse
- **Action :** accumuler `(mémoire, entrée, 1.0)` et `(café, thé, 1.0)`.
- **Attendu :** les accents sont préservés, `mémoire` ≠ `memoire`, `Math` ≠ `math`
  (ou fusionnés — décide, mais teste).

## 7. Performance (l'exercice de validation de l'étape)

Reprend l'exercice de la roadmap. Seuils indicatifs, à ajuster selon ta machine,
mais l'**ordre de grandeur** doit tenir.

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

**Les 21 tests passent.** Ton lanceur affiche `21/21 — étape 1 validée` ou liste
précisément les échecs. Tant qu'un seul échoue, l'étape n'est pas franchie.

Deux tests portent la thèse et ne doivent **jamais** être rouges : **T1.2**
(on modifie, la valeur change) et **T1.12** (le fichier est lisible par un humain).

---

# Étapes 2 à 7 — à spécifier le moment venu

Les specs de test des étapes suivantes seront écrites quand tu attaqueras chacune,
parce qu'elles dépendent de ce que l'étape 1 aura révélé. Aperçu de ce qu'elles
couvriront (pour que tu conçoives l'étape 1 sans te fermer de portes) :

| Étape | Ce que les tests vérifieront |
|---|---|
| **2 — rôles** | un lien porte un rôle ; somme sur les rôles = association (T1.x rejoués) ; tranche par rôle = chemin |
| **3 — portée** | le test des six inversions (No dog can fly, etc.) ; colonnes creuses, défaut non stocké |
| **4 — réification** | une croyance n'est pas un fait ; récursion à trois niveaux |
| **5 — parcours** | diffusion, marche dirigée, reconstitution d'une phrase depuis ses arêtes |
| **6 — échelle** | Wikipédia rechargé en secondes ; calques de portée distincts |
| **7 — Cortex** | les quatre démonstrations de `penser.py`, enrichies des rôles |

**Contrainte de conception venue des étapes futures, à respecter dès l'étape 1 :**
un nœud est désigné par un **entier** interne, jamais couplé à son texte (permet
rôles, réification, multilingue plus tard sans refonte — cours 1, décision D8).

# ÉTAPE 4 — La portée de vérité, la surface, le temps, la source

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. Négation,
modalité, temps, quantité (D2) ; plus les traits de surface (D4), le timecode (5.8) et la
provenance (5.9).

**Couvre :** famille C entière (les inversions), famille H (surface).

**Exercice de l'étape — le test des six inversions :** *No dog can
fly* (le graphe ne doit pas affirmer que les chiens volent), *Robert can swim* (possibilité
≠ fait), *All cats hunt* ≠ *Some cats hunt*, *Rome was the capital* (passé), *dogs are
faster than cats* (ordre), *the highest mountain* (superlatif).

## B4.1 — Les colonnes creuses de portée

**Ce que c'est :** stocker négation / temps / modalité / quantification **hors** du CSR,
en **colonnes creuses** — une colonne par attribut, où **le défaut n'est jamais stocké**
(D2). Un événement neutre (présent, affirmatif, non modal) n'apparaît dans aucune colonne :
coût zéro octet.

**Pourquoi :** la quasi-totalité des événements sont neutres. Un bloc fixe par nœud paierait
des octets pour dire « rien ». La colonne creuse ne stocke que les exceptions.

**Dépend de :** B2.2 (les attributs de portée se posent sur l'événement) et B2.1 (la
quantification se pose sur l'arête de rôle, D2).

**Ce qu'elle stocke (par type, D2) :**
- **négation** : un **bitmap** (1 bit/nœud) ou roaring — « quels événements sont niés ».
  100 M nœuds = 12,5 Mo (cours `libraries/06-roaring`).
- **temps, modalité, aspect** : une colonne creuse `(id, u8)` triée — seulement les
  non-défaut.
- **quantification** (`all`/`no`/`some`) : une colonne creuse sur les **arêtes**.

**Ce qu'elle expose :** lire/écrire l'attribut de portée d'un événement ou d'une arête ;
et — gratuit — « quels événements sont niés/au passé/modaux » directement depuis la
colonne (chaque colonne est un index).

**Validation (les six inversions) :**
- *No dog can fly* → l'événement `fly` porte négation **et** quantification `no` **et**
  modalité `can` ; une requête « les chiens volent-ils ? » répond non.
- *Robert can swim* → `swim` porte modalité `can` ; distinct d'un fait.
- *All cats hunt* ≠ *Some cats hunt* → deux quantifications distinctes, deux résultats.
- *Rome was the capital* → `est_un/identité` au temps passé.

**Piège :** négation et quantification ne se posent **pas** au même endroit — négation sur
l'**événement**, quantification sur l'**arête de rôle** (D2). Ne les confonds pas.

**Specs & cours :** SPECS-A-CADRER **D2** ; SPECS-GLOBALES catalogue famille C ; cours
`libraries/06-roaring`.

## B4.2 — Les traits de surface (histogrammes)

**Ce que c'est :** nombre, défini, flexion, degré (famille H) — les traits qui servent à
**reconstituer** la phrase et au futur décodeur. Ils s'accumulent en **histogrammes** sur
le chemin dédupliqué (D4).

**Pourquoi :** `the cat runs` et `the cats run` partagent le squelette `cat → run` ; on ne
duplique pas le chemin, on accumule une distribution : `nombre : { sing: 300, plur: 700 }`.
Le défaut (singulier-présent) n'est pas stocké.

**Dépend de :** B2.2, B4.1 (même mécanique de colonne creuse, valeur = histogramme).

**Ce qu'elle stocke :** une colonne creuse par trait, valeur = petit histogramme
`(catégorie → compte)`.

**Validation :** ingérer 10× `cats run` et 3× `cat runs` → le chemin `cat → run` porte
`nombre : { plur: 10, sing: 3 }`. Un chemin toujours neutre ne porte **aucun** histogramme.

**Piège :** limite assumée (D4) — on perd la **corrélation** entre traits (marges, pas la
loi jointe). Ne cherche pas à la garder ; si l'occurrence exacte est requise, c'est la
mémoire courte, pas le savoir.

**Specs & cours :** SPECS-A-CADRER **D4** ; SPECS-GLOBALES catalogue famille H.

## B4.3 — Le timecode

**Ce que c'est :** chaque **incrément de poids** (ou chaque chemin) porte une **date**
(SPEC-ARCHITECTURE 5.8). `🔸`

**Pourquoi :** la révision de croyance. `Pluton →identité→ planète` (poids 50 000, vieux)
vs `Pluton →non-identité→ planète` (poids 200, récent) : la fréquence brute répond « oui »,
faux. La date permet de pondérer par la récence sans effacer l'ancien.

**Dépend de :** B2.1. Indépendante de B4.1/B4.2.

**Ce qu'elle stocke :** une date par incrément — le plus simple : un `u32` (jour ou
horodatage compressé) dans une colonne parallèle, ou une date agrégée par arête (dernière
vue + première vue). `⬜` **À trancher (SPECS-GLOBALES §5 #8)** : date par incrément (fin,
lourd) vs date agrégée par arête (léger, suffisant ?).

**Ce qu'elle expose :** lire la date d'une arête ; une lecture « poids pondéré par
récence » (la courbe exacte est un choix Cortex, 5.8, `⬜`).

**Validation :** deux arêtes contradictoires de dates différentes → la lecture pondérée
par récence classe la récente au-dessus, **sans** que l'ancienne disparaisse (elle reste
lisible, datée).

**Piège :** `Date.now()` n'existe pas dans un contexte reproductible de test — la date
doit être **passée en paramètre** à l'ingestion, jamais lue de l'horloge dans le code de
stockage. (Aussi : ça rend les tests déterministes.)

**Specs & cours :** SPEC-ARCHITECTURE 5.8 ; SPECS-GLOBALES §5 #8.

## B4.4 — La provenance

**Ce que c'est :** chaque arête (ou incrément) porte une **référence de source** — au
minimum un id de document (SPEC-ARCHITECTURE 5.9). `🔸`

**Pourquoi :** pour une base qu'un humain **vérifie et corrige** (la thèse), il faut
pouvoir remonter au texte d'origine ; et la fiabilité de source pèse dans la révision de
croyance (B4.3).

**Dépend de :** B2.1. Indépendante de B4.3.

**Ce qu'elle stocke :** un id de source par arête/incrément, dans une colonne parallèle ;
plus une table `id_source → référence` (comme la table de symboles). `⬜` **Forme exacte à
trancher (SPECS-GLOBALES §5 #8)** : une source par arête vs une liste de sources par arête.

**Validation :** lire une arête → remonter à son/ses document(s) d'origine.

**Piège :** ne stocke pas la référence en clair sur chaque arête (des millions de fois le
même chemin de fichier). Interne-la en id, comme les symboles (D8, même principe).

**Specs & cours :** SPEC-ARCHITECTURE 5.9 ; lien avec le point ouvert #12 (le texte brut
sur disque).

---


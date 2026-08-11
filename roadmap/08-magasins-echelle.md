# ÉTAPE 8 — Les magasins, la consolidation, l'échelle

**Objectif :** les trois magasins (savoir / projet / chat) dans un espace ; la fusion
court→long (passe nocturne) ; le passage à l'échelle du corpus complet.

**Exercice de l'étape :** charger Wikipédia entier ; ajouter un calque
projet de 1 000 notions ; une recherche remonte les deux, distinguables par étiquette ;
éteindre/rallumer → rechargé à l'identique en secondes ; éditer le savoir sans toucher au
projet.

## B8.1 — La portée de stockage (étiquette de magasin)

**Ce que c'est :** une étiquette `portée` sur nœuds/liens : `savoir` (modèle) / `projet`
(archive) / `chat` (contexte) — un seul espace géométrique, distingués par l'étiquette
(SPEC-ARCHITECTURE 5.2, obligatoire).

**Pourquoi :** une recherche remonte d'un coup le savoir **et** ce qui a été dit dans le
projet, classés par la même mesure, la frontière étant une étiquette — sans contaminer le
savoir.

**Dépend de :** B1 (encore une étiquette — même machinerie que hauteur/aspect).

**Ce qu'elle stocke :** une colonne `portée` (`u8`).

**Validation (l'exercice) :** ajouter un calque projet de 1 000 notions au savoir ; une
recherche remonte les deux, filtrables par portée ; éditer le savoir sans toucher au projet.

**Piège :** l'étiquette est **obligatoire** (5.2) — un nœud sans portée contamine tout.
Défaut explicite `savoir`, jamais « indéfini ».

**Specs & cours :** SPEC-ARCHITECTURE 5.1–5.2 ; SPECS-GLOBALES §2.4, §4.6.

## B8.2 — La consolidation court → long (passe nocturne)

**Ce que c'est :** fusionner un lot de chemins de portée `chat`/`projet` dans le savoir
`modèle` (SPEC-ARCHITECTURE 5.7). `🔸`

**Pourquoi :** c'est l'apprentissage-par-l'usage : le court terme du jour devient savoir la
nuit. Et c'est la raison de rkyv (charger → fusionner → réécrire).

**Dépend de :** B8.1, B6 (rkyv, `from_bytes`/`to_bytes`), B2.2 (dédup par squelette).

**Ce qu'elle expose :** `consolider(lot_de_chemins)` → charge le savoir, fusionne (dédup
par squelette + somme des poids + maj des colonnes), **promeut la portée** (chat/projet →
modèle), date (B4.3) et trace la source (B4.4), réécrit.

**Validation :** un chemin dit en `chat` (poids 1), consolidé, apparaît en `modèle`
fusionné au chemin `modèle` de même squelette ; son poids s'ajoute ; sa date est celle de
la consolidation.

**Piège :** **quels** chemins promouvoir est une **politique Cortex** (5.7.3, `⬜`), pas
takalaya. takalaya fournit `consolider(lot)` ; Cortex décide le lot. Ne code pas la
sélection ici.

**Specs & cours :** SPEC-ARCHITECTURE 5.7 ; SPECS-GLOBALES §4.8.

## B8.3 — L'échelle (mmap, quand gros)

**Ce que c'est :** quand le graphe devient gros, ouvrir le fichier en **mmap** au lieu de
le lire en entier — démarrage instantané, l'OS pagine à la demande (D10, cours
`libraries/02-memmap2`). `⬜` reporté jusqu'à ce que la taille l'exige.

**Pourquoi :** un fichier rkyv se lit aussi en zéro-copie via mmap (`access` sur les octets
mappés) ; on n'y passe que quand la base dépasse le confort RAM (au-delà des ~8 Go de
5.6.7).

**Dépend de :** B6 (rkyv) — pas de refonte, le même fichier se mmap.

**Validation :** ouvrir une grosse base en mmap → temps d'ouverture quasi nul ; les
lectures paginent à la demande ; les résultats identiques à la lecture pleine.

**Piège :** ne fais **pas** cette brique tant que la lecture pleine suffit (D10 : « pas de
LSM tant que la ré-ingestion suffit »). C'est une optimisation de fin, pas un prérequis.

**Specs & cours :** SPECS-A-CADRER **D10** ; SPEC-ARCHITECTURE 5.6.7 ; cours
`libraries/02-memmap2`.

---


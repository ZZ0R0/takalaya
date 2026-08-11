# TAKALAYA — roadmap détaillée, brique par brique

> **Rôle de ce document.** La feuille de route dérouable. Tu la lis **dans l'ordre**,
> et chaque brique te dit quoi construire, pourquoi, ce qu'elle stocke, ce qu'elle
> expose, comment la valider, et le piège à éviter. **Tu écris le code** ; ce document
> donne la sémantique, pas l'implémentation (les noms sont à toi, D9).
>
> - **Ce dossier `roadmap/`** = un fichier par partie à coder. Lis-les **dans l'ordre**,
>   `00` → `10`. Chaque `NN-*.md` est une étape ; ses briques sont détaillées dedans.
> - `01-noyau.md` contient le détail complet des briques B1–B8 de l'étape 1, **précédé de
>   `B0` — poser la base propre** (la première chose à faire).
> - `../MODELE.md` = **la forme des objets** (duet / triplet / nœud-événement) — à lire en
>   premier, c'est ce qui répond à « quelle forme d'arête, à quelle étape ».
> - `../SPECS-GLOBALES.md` = ce qu'il faut stocker (objets §2, catalogue §3, opérations §4).
> - `../SPECS-A-CADRER.md` = les décisions de forme (D1–D10).
> - `../../SPEC-ARCHITECTURE.md` (Cortex) = le pourquoi, côté modèle.
> - `../cours/` = les techniques (graphe, vecteurs creux, persistance, parcours, Rust, PyO3).

**Légende d'état :** `✅` décidé · `🔸` proposé, validé mais à confirmer en codant ·
`⬜` ouvert, à trancher au moment venu.

**Gabarit d'une brique :** *Ce que c'est · Pourquoi · Dépend de · Ce qu'elle stocke ·
Ce qu'elle expose · Validation (chiffrée) · Piège · Specs & cours.*

**Règle d'or (héritée de la roadmap) :** on ne passe à l'étape suivante que si
l'exercice de validation de la précédente passe. Une brique n'est finie que si ses
tests unitaires Rust sont verts.

---

## Le graphe de dépendances, toutes étapes

```
ÉTAPE 1  noyau lisible/éditable        B1..B8   (détail dans 01-noyau.md)
   │
ÉTAPE 2  rôles + nœud-événement        B2.1 rôle · B2.2 événement · B2.3 deux lectures · B2.4 index inversé
   │
ÉTAPE 3  réification + détours         B3.1 cible = événement · B3.2 récursion · B3.3 détours
   │
ÉTAPE 4  portée de vérité + traces     B4.1 colonnes creuses · B4.2 surface · B4.3 timecode · B4.4 provenance
   │
ÉTAPE 5  parcours (raisonneur)         B5.1 diffusion · B5.2 marche dirigée · B5.3 chemin ordonné
   │
ÉTAPE 6  calques de hauteur            B6.1 hauteur · B6.2 liens is-a/couvre + schémas · B6.3 navigation
   │
ÉTAPE 7  calques d'aspect              B7.1 étiquette d'aspect · B7.2 décomposition phonétique
   │
ÉTAPE 8  magasins + échelle            B8.1 portée de stockage · B8.2 consolidation · B8.3 mmap
   │
ÉTAPE 9  export (visualiseur)          B9.1 voisinage k-sauts · B9.2 chemin/trace
   │
ÉTAPE 10 intégration Cortex            B10.1 PyO3 · B10.2 bascule du stockage
```

Chaque étape ne dépend que de ce qui est au-dessus. À l'intérieur d'une étape, les
briques non enchaînées peuvent se faire en parallèle (indiqué au cas par cas).

**La graine à ne jamais oublier (D8) :** un nœud est un **entier**, jamais couplé à son
texte. C'est ce qui rend gratuits, plus tard : les rôles, la réification (un événement
est un id comme un autre), le multilingue, et les hauteurs d'abstraction. Toute brique
qui manipule un nœud manipule un `u32`, pas une chaîne.

---

# Vue d'ensemble et ordre de travail

```
1  noyau              → 21 tests (PLAN-CONSTRUCTION) ; on modifie, la sortie change
2  rôles + événement  → une source, deux lectures ; un événement à N rôles
3  réification        → une croyance n'est pas un fait ; récursion à 3 niveaux
4  portée + traces    → les six inversions ; timecode ; provenance
5  parcours           → reconstituer une phrase depuis ses arêtes
6  hauteur            → un schéma généralise et reste auditable (≥80 %)
7  aspect             → le son lie le vocabulaire, garde l'accord
8  magasins + échelle → Wikipédia rechargé en secondes ; consolidation nocturne
9  export             → un voisinage / une trace sérialisables
10 Cortex             → les quatre démonstrations passent, enrichies
```

**Ce qui peut se faire en parallèle :** dans chaque étape, les briques non enchaînées
(indiqué « indépendante de »). Entre étapes, non : l'exercice de validation d'une étape est
la porte de la suivante.

**Ce qui reste `⬜` (à trancher au moment venu, ne bloque pas la base) :**
- l'**induction** des schémas (étape 6) — problème Cortex, takalaya ne fait que stocker/lire.
- la **granularité du timecode** et la **forme de la provenance** (étape 4, SPECS-GLOBALES §5 #8).
- la **phonétique** : calque séparé ou fusionné à la surface (étape 7, §5 #9).
- la **politique de consolidation** (étape 8) — Cortex.
- l'**index inversé** matérialisé vs recalculé à l'échelle (étape 2 / étape 8).

**Le fil rouge de toute la roadmap :** une seule machinerie — nœuds (entiers) + liens
typés + colonnes creuses d'étiquettes (portée, hauteur, aspect, temps, source). Chaque
étape après la 5 **ajoute une étiquette ou un type de lien**, jamais une refonte. C'est ce
qui rend la suite constructible sans revenir en arrière.

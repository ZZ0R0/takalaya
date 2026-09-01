# Cours 0 — Panorama : le paysage des bases de données de savoir

> La carte avant le territoire. Ce cours situe les grandes familles de bases de
> données, nomme les systèmes réels à étudier, et place takalaya dedans. Les
> cours suivants creusent chaque technique.

---

## 1. La distinction qui organise tout : ingestion vs restitution

Une base de données de ce type a **deux régimes opposés**, et presque toutes les
décisions techniques en découlent.

| | **Ingestion** (écriture) | **Restitution** (lecture) |
|---|---|---|
| Ce qu'on fait | construire le graphe depuis le texte | interroger, parcourir, chercher |
| Motif d'accès | massif, séquentiel, par lots | ponctuel, aléatoire, latence faible |
| Ce qu'on optimise | le débit (documents/seconde) | le temps de réponse (millisecondes) |
| Structure idéale | append-only, tampons, tri par lots | index, tri figé, accès direct |

**Le piège classique :** une structure optimale pour l'un est mauvaise pour
l'autre. Écrire vite veut dire ajouter sans trier ; lire vite veut dire tout
avoir trié d'avance. Les vraies bases résolvent ça en **séparant les deux** : on
ingère dans une forme, puis on **compacte** vers une forme de lecture.

> Takalaya est aujourd'hui en conception de son **ingestion**. Mais chaque choix
> d'ingestion doit se demander « est-ce que ça rendra la restitution possible ? ».
> Le cours 4 traite la restitution ; les cours 1 à 3 la préparent.

---

## 2. Les quatre familles à connaître

Takalaya est un croisement des quatre. Il faut comprendre chacune pour savoir
quoi emprunter.

### 2.1 — Le moteur de recherche (index inversé)

Le modèle : pour chaque **terme**, la liste des documents qui le contiennent.
« chat » → [doc 3, doc 17, doc 42]. Cette liste s'appelle une **posting list**.

**Pourquoi ça te concerne directement :** ton « vecteur creux à dimensions
nommées » **est** un index inversé. La notion `math` avec ses liens
`(science 0,8), (calcul 0,6)` — c'est exactement une posting list où les
« documents » sont d'autres notions et le poids remplace le décompte.

- **Système de référence : Lucene** (Java, le moteur derrière Elasticsearch).
- **En Rust : Tantivy** — réimplémentation de Lucene, à lire absolument, c'est le
  code le plus proche de ce dont tu as besoin.
- Concept avancé : **SPLADE** — recherche par vecteurs creux *appris*, à
  dimensions nommées. La preuve académique que ton approche fonctionne.

→ Cours 2.

### 2.2 — La base de données graphe

Le modèle : des nœuds, des arêtes typées, on parcourt de proche en proche.

- **Property graph : Neo4j** — nœuds et arêtes portent des propriétés clé-valeur.
  Langage de requête Cypher. À étudier pour le modèle, pas pour l'implémentation.
- **Triplestore / RDF** — tout est triplet (sujet, prédicat, objet). Indexé dans
  plusieurs ordres (SPO, POS, OSP) pour requêter dans tous les sens. C'est le
  modèle le plus proche de tes `(source, rôle, cible)`.
- **RDF-star** — l'extension qui permet un triplet *sur* un triplet. C'est ta
  réification.

→ Cours 1 (stockage) et 6 (modèle de triplets).

### 2.3 — La base de données vectorielle

Le modèle : chaque objet est un vecteur, on cherche les plus proches.

- **FAISS** (Meta, C++) — la bibliothèque de référence pour la recherche de
  similarité. À connaître pour le vocabulaire.
- **Qdrant, LanceDB** (Rust) — bases vectorielles modernes en Rust, exactement ton
  cas d'architecture (cœur Rust + API Python).
- Algorithme central : **HNSW** (Hierarchical Navigable Small World) — pour
  vecteurs **denses**. Point important : **tes vecteurs sont creux et nommés, donc
  HNSW ne te concerne PAS directement** — ta recherche passe par l'index inversé
  (2.1). À comprendre pour savoir pourquoi tu ne l'utilises pas.

→ Cours 4 (mentionné), le gros est en cours 2.

### 2.4 — Le moteur de stockage (storage engine)

La couche sous toutes les autres : comment poser des octets sur le disque et les
relire vite.

- **RocksDB** (Meta, C++) — le moteur LSM de référence (expliqué cours 3).
- **sled** (Rust) — moteur embarqué en Rust, à lire.
- Techniques : fichiers **memory-mapped** (mmap), journaux **append-only**,
  arbres **LSM**.

→ Cours 3.

---

## 3. Les systèmes à lire dans l'ordre

Si tu ne devais étudier que ceux-là, dans cet ordre :

1. **Tantivy** (Rust) — parce que c'est un index inversé en Rust, ton cœur.
   `github.com/quickwit-oss/tantivy`
2. **petgraph** (Rust) — la bibliothèque de graphes Rust standard, pour voir
   comment on représente un graphe sans les pièges du langage.
   `github.com/petgraph/petgraph`
3. **sled** (Rust) — un moteur de stockage embarqué complet et lisible.
   `github.com/spacejam/sled`
4. **Qdrant** (Rust) — une base vectorielle de production, pour l'architecture
   d'ensemble et le binding Python. `github.com/qdrant/qdrant`

---

## 4. Le livre unique, s'il n'y en avait qu'un

**« Designing Data-Intensive Applications », Martin Kleppmann** (O'Reilly, 2017).
La référence sur les moteurs de stockage, l'indexation, la sérialisation, la
réplication. Les chapitres 3 (storage & retrieval) et 4 (encoding) sont
directement ton sujet. Tout le reste du cursus en découle.

---

## 5. Où se situe takalaya — le trou qu'il comble

Rappel de la revue faite en spec : aucune famille seule ne suffit.

```
              lisible / éditable        opaque / rapide
              (symbolique)              (vectoriel dense)
récursif   ┌──────────────────────┬──────────────────────┐
réifiable  │  RDF-star            │                      │
           │  (pas de proximité)  │                      │
           ├──────────────────────┼──────────────────────┤
plat       │  index inversé       │  HNSW / FAISS        │
           │  (pas de récursion)  │  (illisible)         │
           └──────────────────────┴──────────────────────┘

           takalaya vise le coin haut-gauche AVEC la proximité
           du bas — lisible, réifiable, ET géométrique.
```

**Ce que tu empruntes à chacun :**
- l'**index inversé** pour le stockage vecteur-creux-nommé et la proximité (Tantivy) ;
- l'**indexation multi-ordre des triplets** pour requêter les rôles dans tous les
  sens (triplestores RDF) ;
- la **réification** pour les propositions enchâssées (RDF-star) ;
- le **moteur de stockage** append-only + compaction pour l'échelle (RocksDB/sled) ;
- les **algorithmes de parcours** pour la restitution (spreading activation,
  PageRank personnalisé).

Aucun ne te donne le tout. Le travail de takalaya, c'est l'**assemblage**.

---

## 6. Le plan des cours

| # | Cours | Phase | Ce que tu sauras faire |
|---|---|---|---|
| 1 | Représenter un graphe en mémoire | ingestion | stocker nœuds et arêtes en Rust sans te battre avec le compilateur |
| 2 | Vecteurs creux et index inversé | ingestion | le cœur : le vecteur-creux-nommé et sa recherche |
| 3 | Persistance et sérialisation | ingestion | poser le graphe sur disque et le relire vite |
| 4 | Parcours et restitution | restitution | diffusion, marche, recherche de voisins |
| 5 | Modèles de triplets et réification | modèle | stocker `(source, rôle, cible)` et les assertions enchâssées |
| 9 | Le PMI, des maths au Rust | modèle | la mesure de poids du projet : formule, monde A/B, cache, validation chiffrée |

Les cours 1-3 sont ta phase actuelle. Le 4 et le 5 préparent la restitution, que
tu as raison d'anticiper : ils imposent des contraintes sur l'ingestion (par
exemple, indexer les triplets dans plusieurs ordres coûte à l'écriture mais rend
la lecture possible).

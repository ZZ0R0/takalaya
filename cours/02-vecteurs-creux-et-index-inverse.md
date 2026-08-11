# Cours 2 — Vecteurs creux et index inversé

> **Le cœur de takalaya.** Ton « vecteur creux à dimensions nommées » est un
> index inversé, la structure qui fait tourner tous les moteurs de recherche
> depuis quarante ans. Ce cours montre pourquoi, comment ça se code, et comment on
> cherche dedans.

---

## 1. Rappel : ce qu'est ton objet

Une notion est un vecteur. Mais pas un vecteur dense (une liste de 1024 nombres
sans nom). Un vecteur **creux** (presque tout à zéro) dont **les dimensions ont un
nom** — chaque dimension est une autre notion.

```
math = { science: 0.8, calcul: 0.6, physique: 0.3 }
```

Vu autrement : `math` a un lien pondéré vers `science`, `calcul`, `physique`.
**Vecteur creux nommé et liste de liens sont le même objet.** C'est le pont entre
« espace vectoriel » et « graphe » — les deux vues de takalaya.

---

## 2. L'index inversé : la même idée, vue par les moteurs de recherche

Un moteur de recherche répond à « quels documents contiennent le mot *chat* ? ».
Pour ça, il **inverse** la relation naturelle.

- Relation naturelle (**index direct**) : document → mots qu'il contient.
- Relation inversée (**index inversé**) : mot → documents qui le contiennent.

```
chat  → [doc3, doc17, doc42]
chien → [doc17, doc99]
```

Chaque liste s'appelle une **posting list** (liste d'occurrences). C'est
l'invention centrale de Lucene, d'Elasticsearch, de Google.

**Le lien avec toi :** remplace « document » par « notion voisine » et ajoute un
poids. Ta notion `math` **est** une posting list :

```
math → [(science, 0.8), (calcul, 0.6), (physique, 0.3)]
```

Tu n'inventes pas une structure exotique. Tu construis un index inversé pondéré.
Et il en existe une version académique exacte : **SPLADE** (2021), un modèle qui
apprend des vecteurs creux à dimensions nommées pour la recherche — la preuve que
ton approche est fondée et compétitive.

---

## 3. Comment on le stocke

Deux niveaux : la forme d'ingestion (souple) et la forme de lecture (compacte).
C'est le même principe qu'au cours 1.

### 3.1 — Ingestion : par notion, extensible

```rust
// pendant la construction, on accumule
index: HashMap<u32, Vec<(u32, f32)>>   // notion -> [(voisin, poids)]
```

### 3.2 — Lecture : CSR, exactement comme le graphe

L'index inversé compacté **est** le CSR du cours 1. Il n'y a pas deux structures :
ton graphe et ton index inversé sont la même chose. C'est ce qui unifie tout.

```rust
struct Index {
    debuts: Vec<u64>,     // debuts[notion]..debuts[notion+1]
    voisins: Vec<u32>,    // les dimensions nommées, triées
    poids: Vec<f32>,
}
```

**Décision de tri, importante :** dans quel ordre trier les voisins d'une notion ?
- **par nom (id croissant)** → permet l'intersection rapide de deux listes (§ 5) ;
- **par poids décroissant** → permet de lire les k plus forts liens sans tout
  parcourir.

Les moteurs de recherche gardent souvent **les deux** ou trient par id et gardent
un index annexe. À trancher selon ce que la restitution demande le plus.

---

## 4. Compresser les posting lists

À l'échelle, ces listes sont énormes. Deux techniques standard, à connaître.

### 4.1 — Codage par différences (delta encoding)

Les voisins sont triés par id croissant : `[104, 108, 205, 340]`. Au lieu de
stocker les ids, on stocke les **écarts** : `[104, 4, 97, 135]`. Les écarts sont
petits, donc codables sur peu de bits (codage à longueur variable, *varint*).
C'est ce que fait Lucene. Gain : souvent 4× à 8× sur les listes d'ids.

### 4.2 — Bitmaps compressés (roaring bitmaps)

Quand une posting list est très dense, on la représente comme un masque de bits
compressé. **Roaring Bitmap** est le format standard (utilisé par Lucene, Druid,
bien d'autres). À connaître, pas forcément à implémenter en V1.

> Pour takalaya, la compression n'est pas urgente : commence sans, mesure la
> taille, ajoute le delta encoding si le disque coince. Le cours 3 y revient.

---

## 5. Chercher : les deux questions de restitution

Ton index sert à deux questions, toutes deux résolues par l'index inversé — **pas
par HNSW** (qui est pour les vecteurs denses, cf. cours 0 § 2.3).

### 5.1 — « Quels sont les liens de `math` ? »

Trivial : c'est la posting list de `math`, lue directement. Une plage du CSR.
C'est ta lecture humaine et l'accès de base du raisonneur.

### 5.2 — « Quelles notions ressemblent à `math` ? »

Ta définition de la proximité (spec 2.2) : deux notions sont proches si elles
**pointent vers les mêmes voisins**. `math` et `physique` sont proches parce
qu'elles pointent toutes deux vers `science`, `calcul`…

C'est une **intersection de posting lists pondérée**. L'algorithme, tel que le
font les moteurs de recherche :

```
pour chercher les notions proches de `math` :
  candidats = dictionnaire vide (notion -> score)
  pour chaque (voisin, poids_math) dans les liens de math :
      pour chaque (autre, poids_autre) dans les liens de `voisin`  ← index inversé du voisin
          candidats[autre] += poids_math * poids_autre
  rendre les candidats de plus haut score
```

C'est exactement l'algorithme d'un moteur de recherche qui score des documents
par termes partagés (le modèle « TF-IDF » / « BM25 » — à connaître de nom). Ta
nouveauté : les « termes » sont des notions, et le graphe est réflexif (les
notions sont à la fois les objets cherchés et les dimensions).

**Point de conception :** pour que 5.2 soit rapide, il faut l'index **dans les
deux sens** — « `math` pointe vers qui » (posting list directe) et « qui pointe
vers `science` » (posting list inverse). C'est une contrainte d'ingestion imposée
par la restitution : tu paies à l'écriture pour pouvoir lire vite. Exactement le
principe du cours 0.

---

## 6. La double indexation, généralisée

Ta relation de base est `(source, rôle, cible)`. La restitution voudra
l'interroger dans tous les sens :

- « les liens sortants de `math` » → index par **source**
- « qui pointe vers `science` » → index par **cible**
- « toutes les relations `agent` » → index par **rôle**

Les triplestores RDF résolvent ça en **indexant les triplets plusieurs fois**,
dans des ordres différents : SPO (sujet-prédicat-objet), POS, OSP. Chaque ordre
répond vite à une forme de question. Le prix : trois copies de l'index. Le
bénéfice : toute question a un index qui y répond directement.

> **Décision pour takalaya (liée à D-restitution) :** combien d'ordres indexer ?
> Deux (source→ et cible→) suffisent pour la proximité et le parcours. Un
> troisième par rôle si le raisonneur filtre souvent par rôle. À mesurer, pas à
> supposer — mais à **prévoir dès l'ingestion**, car ajouter un ordre après coup
> = tout réindexer.

---

## 7. Ce qu'il faut retenir

- Ton vecteur-creux-nommé **est** un index inversé pondéré. Rien à inventer sur la
  structure ; tout à assembler.
- Il se stocke en CSR — **la même structure que le graphe du cours 1**. Graphe et
  index sont un seul objet.
- La recherche de proximité est une intersection de posting lists, pas du HNSW.
- La restitution impose d'indexer dans plusieurs sens dès l'ingestion.

---

## 8. Exercice de compréhension

1. Pourquoi « vecteur creux à dimensions nommées » et « posting list pondérée »
   sont-ils le même objet ?
2. Pourquoi HNSW ne te concerne-t-il pas, alors que c'est l'algo star des bases
   vectorielles ?
3. Pour trouver les notions proches de `math`, de quel index as-tu besoin en plus
   de la posting list de `math` ?
4. Pourquoi le choix du nombre d'ordres d'indexation est-il une décision
   d'**ingestion** alors qu'il sert la **restitution** ?

---

## Références

- **Tantivy** (Rust) — `github.com/quickwit-oss/tantivy`, le module `postings`
- **Lucene** — la documentation du format d'index inversé (concepts, pas le code
  Java)
- **SPLADE** — Formal et al., 2021, « SPLADE: Sparse Lexical and Expansion Model »
  (à vérifier) — la version apprise de ton idée
- **Roaring Bitmaps** — `roaringbitmap.org`
- **BM25 / TF-IDF** — Kleppmann n'en parle pas ; voir « Introduction to
  Information Retrieval », Manning, Raghavan & Schütze (gratuit en ligne), ch. 6

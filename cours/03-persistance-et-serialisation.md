# Cours 3 — Persistance et sérialisation

> Comment poser le graphe sur le disque et le relire vite. C'est ce qui sépare un
> prototype qui reconstruit tout à chaque lancement d'une vraie base de données.

---

## 1. Deux problèmes distincts, souvent confondus

- **Sérialisation** : transformer tes structures mémoire en octets, et l'inverse.
- **Persistance** : organiser ces octets sur le disque pour les modifier et les
  relire sans tout recharger.

On peut sérialiser sans vraie persistance (écrire un gros fichier, le relire en
entier). C'est le point de départ, souvent suffisant longtemps.

---

## 2. Le niveau 0 : un fichier, tout ou rien

Le plus simple, et à ne pas mépriser : sérialiser toute la structure dans un
fichier, la relire en entier au démarrage.

Pour du CSR (cours 1), c'est trivial : trois tableaux d'entiers et de flottants
s'écrivent tels quels.

```rust
// écrire : les octets bruts des tableaux, bout à bout
fichier.write_all(bytemuck::cast_slice(&debuts))?;
fichier.write_all(bytemuck::cast_slice(&cibles))?;
fichier.write_all(bytemuck::cast_slice(&poids))?;
```

> `bytemuck` (crate Rust) réinterprète un `&[u32]` comme un `&[u8]` sans copie.
> C'est la façon idiomatique d'écrire des tableaux numériques bruts.

- ✅ Simple, rapide, suffisant tant que le graphe tient en RAM et qu'on le
  reconstruit rarement.
- ❌ Pour modifier une seule arête, il faut tout réécrire. Pas de mutation fine.

**C'est ton point de départ recommandé.** Ne construis pas un moteur de stockage
avant d'en avoir besoin.

---

## 3. Les formats de sérialisation, et lequel choisir

Trois familles, du plus simple au plus outillé.

### 3.1 — Octets bruts (§ 2)

Tu décides toi-même de la disposition. Le plus rapide, le plus compact, le plus
fragile (un changement de structure casse la relecture). Bon pour des tableaux
numériques stables comme le CSR.

### 3.2 — Format binaire outillé

Une bibliothèque décrit tes structures et gère l'aller-retour.

- **bincode** (Rust) — sérialise une structure Rust en binaire, simplement.
- **rkyv** (Rust) — sérialisation « zéro-copie » : les données sur disque ont déjà
  la forme mémoire, on les utilise **sans les désérialiser**. C'est très proche du
  mmap (§ 4) et très rapide. À regarder de près pour ton cas.
- **FlatBuffers / Cap'n Proto** — mêmes idées, venues du C++, utilisées à grande
  échelle. Pour le vocabulaire.

### 3.3 — Format lisible (texte)

JSON, ou ton propre format texte. Lent et volumineux, **mais lisible et éditable
à la main** — ce qui est ta thèse.

> **Recommandation takalaya :** garde **les deux**, comme ton Cortex actuel. Une
> forme binaire compacte pour charger vite, une forme texte pour lire et éditer.
> Ce n'est pas de la redondance, c'est deux usages : la machine lit le binaire,
> l'humain lit le texte. Tu l'as déjà fait (`graphe.npz` + `graphe.txt`).

---

## 4. Le niveau 1 : les fichiers memory-mapped (mmap)

La technique clé des bases de données modernes, à comprendre absolument.

**L'idée :** au lieu de *lire* un fichier dans un tampon mémoire, on demande au
système d'exploitation de faire *apparaître le fichier comme s'il était déjà en
mémoire*. Le fichier et la mémoire deviennent la même chose.

```rust
let fichier = File::open("graphe.bin")?;
let carte = unsafe { memmap2::Mmap::map(&fichier)? };
let cibles: &[u32] = bytemuck::cast_slice(&carte[debut..fin]);
// on lit `cibles` comme un tableau normal — le système charge du disque à la demande
```

Pourquoi c'est puissant :
- **Démarrage instantané** : pas de « charger 20 Go en RAM ». Le fichier est
  « mappé » en une fraction de seconde ; les pages sont chargées du disque
  seulement quand on les touche.
- **Plus gros que la RAM** : on peut mapper un fichier de 100 Go sur une machine
  de 32 Go — le système gère quelles pages garder.
- **Partagé** : plusieurs processus mappent le même fichier sans le dupliquer.

C'est ainsi que fonctionnent LMDB, une grande partie de Lucene/Tantivy, et les
bases vectorielles. **Pour takalaya, mmap + CSR + rkyv est probablement la
combinaison cible** : un fichier binaire mappé, lu sans copie, démarrage
immédiat.

Le piège : mmap est excellent en **lecture**, délicat en **écriture concurrente**.
D'où le niveau 2.

---

## 5. Le niveau 2 : écrire sans tout réécrire (append-only et LSM)

Le problème du niveau 0 : modifier une arête = réécrire le fichier. À l'échelle,
inacceptable. Les vraies bases résolvent ça, et la solution est élégante.

### 5.1 — Le journal append-only

**On n'écrit jamais au milieu. On ajoute toujours à la fin.**

```
[créer math→science 0.8]
[créer math→calcul 0.6]
[modifier math→science 0.9]   ← ne remplace pas, ajoute une nouvelle version
[supprimer math→calcul]
```

Pour connaître l'état d'une arête, on lit la **dernière** entrée qui la concerne.
Écrire est toujours rapide (ajout en fin). C'est la base du *write-ahead log*
présent dans toutes les bases de données — la garantie qu'un crash ne perd rien.

### 5.2 — L'arbre LSM (Log-Structured Merge tree)

Le problème du journal pur : il grossit sans fin, et lire devient lent (il faut
parcourir tout l'historique). L'**arbre LSM** résout ça :

1. Les écritures récentes vont dans une petite structure en mémoire (triée).
2. Quand elle est pleine, on la **vide sur disque en un fichier trié** (immuable).
3. Périodiquement, on **fusionne** (compacte) ces fichiers triés en plus gros, en
   éliminant les versions obsolètes et les suppressions.

C'est exactement la séparation ingestion/restitution du cours 0, appliquée au
stockage : on écrit vite (en mémoire, non compacté), on compacte en arrière-plan
vers une forme lisible vite.

**Systèmes de référence :** RocksDB (le LSM le plus utilisé), et **sled** en Rust
— lis sled, c'est un LSM complet et lisible.

> **Pour takalaya : n'implémente pas un LSM en V1.** C'est lourd et tu n'en as pas
> besoin tant que le graphe se reconstruit par ré-ingestion. Commence au niveau 0
> (un fichier), passe au mmap (niveau 1) pour le démarrage rapide, et ne va au LSM
> que si tu as besoin de **mutations fines fréquentes** sans reconstruction — ce
> qui viendra peut-être avec l'auto-modification et les calques projet/chat.

---

## 6. La stratégie recommandée, par étapes

Ne saute pas d'étapes. Chacune suffit longtemps.

| Étape | Technique | Quand |
|---|---|---|
| **A** | un fichier binaire brut (CSR), relu en entier | dès le début, ça marche |
| **B** | + une forme texte lisible en parallèle | pour la thèse (édition humaine) |
| **C** | mmap + rkyv (lecture sans copie, démarrage instantané) | quand le graphe est gros et qu'on relance souvent |
| **D** | journal append-only pour les éditions | quand on modifie sans vouloir tout réécrire |
| **E** | LSM complet | seulement si D ne suffit plus |

Tu es à **A**. La roadmap t'amène à **C** naturellement (étape 6, « rechargé en
secondes »). D et E sont à décider selon l'usage réel, pas d'avance.

---

## 7. Le point qui touche ta thèse

La persistance a une conséquence sur l'**éditabilité**. Si un humain édite le
fichier texte à la main pendant que la base tourne, comment la base le voit-elle ?

Deux modèles :
- **la base possède le fichier** — on édite via l'API, la base réécrit. Sûr,
  mais l'édition « à la main dans un éditeur » n'est pas directe.
- **le fichier est la source de vérité** — la base le relit quand il change.
  Fidèle à la thèse (« ouvrir le graphe et corriger »), mais demande de détecter
  et recharger les changements.

`⬜` C'est une décision à noter dans `SPECS-A-CADRER.md` (proche de D10). Elle
n'est pas urgente, mais elle touche le cœur de ce qui rend takalaya spécial :
un savoir qu'on ouvre et qu'on corrige.

---

## 8. Exercice de compréhension

1. Différence entre sérialisation et persistance ?
2. Pourquoi le CSR est-il si facile à sérialiser en octets bruts ?
3. Qu'est-ce que mmap change au **démarrage** d'une base de 20 Go ?
4. Pourquoi une base qui veut écrire vite n'écrit-elle jamais au milieu d'un
   fichier ?
5. Pourquoi ne dois-tu **pas** commencer par un LSM ?

---

## Références

- **sled** (Rust) — `github.com/spacejam/sled`, un LSM lisible
- **RocksDB** — la doc « RocksDB Overview » (concepts LSM)
- **memmap2** (Rust) — la crate mmap standard
- **rkyv** (Rust) — `rkyv.org`, sérialisation zéro-copie
- **LMDB** — pour voir un moteur mmap pur, très différent du LSM
- Kleppmann, *Designing Data-Intensive Applications*, ch. 3 (« SSTables and LSM-
  Trees ») et ch. 4 (« Encoding and Evolution ») — **les deux chapitres clés**

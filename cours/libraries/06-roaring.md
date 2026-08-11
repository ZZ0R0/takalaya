# roaring — bitmaps compressés

> **Pour l'étape 3 (portée), pas avant.** Quand tu stockeras les colonnes creuses
> d'annotations — « quels événements sont niés ? » — un roaring bitmap représente
> un ensemble d'entiers de façon ultra-compacte et rapide à intersecter. C'est
> l'outil des colonnes booléennes (négation, présence d'un attribut).

---

## 1. Le problème qu'il résout

Rappelle-toi D2 (colonnes creuses) : la négation est un **ensemble d'ids
d'événements** — ceux qui sont niés. `{3, 17, 204, 8801, ...}`. Comment le stocker ?

- **`HashSet<u32>`** : ~4 octets par élément + surcoût, pas d'ordre, lent à
  intersecter.
- **`Vec<u32>` trié** : compact, mais l'intersection reste linéaire.
- **bitmap simple** (1 bit par id possible) : 100 M ids = 12,5 Mo même si 3 sont
  niés — gaspillage si l'ensemble est creux.
- **roaring bitmap** : s'adapte. Dense là où c'est dense, creux là où c'est creux.
  Le meilleur des deux, et intersection/union très rapides.

C'est le format standard de Lucene, Druid, et beaucoup de moteurs — éprouvé.

---

## 2. Installation

```toml
[dependencies]
roaring = "0.10"
```

---

## 3. L'usage de base

```rust
use roaring::RoaringBitmap;

let mut nies = RoaringBitmap::new();
nies.insert(3);       // l'événement 3 est nié
nies.insert(17);
nies.insert(204);

// tester l'appartenance — très rapide
if nies.contains(17) {
    println!("l'événement 17 est nié");
}

let combien = nies.len();      // nombre d'éléments : 3
```

---

## 4. Les opérations d'ensemble — l'intérêt réel

```rust
let mut nies = RoaringBitmap::new();
nies.insert(3); nies.insert(17); nies.insert(204);

let mut passes = RoaringBitmap::new();
passes.insert(17); passes.insert(88);

// intersection : les événements à la fois niés ET au passé
let nies_et_passes = &nies & &passes;    // {17}

// union : niés OU passés
let union = &nies | &passes;             // {3, 17, 88, 204}

// différence : niés mais pas passés
let diff = &nies - &passes;              // {3, 204}
```

Ces opérations sont **très rapides** même sur des millions d'éléments — c'est la
force du format. Pour takalaya : « quels événements sont niés au passé ? » =
intersection de deux colonnes, immédiate.

---

## 5. Où ça sert, précisément

À l'étape 3, chaque **attribut booléen** de portée devient un roaring bitmap :

```
négation  : RoaringBitmap  { ids des événements niés }
possible  : RoaringBitmap  { ids des événements modaux « peut » }
obligatoire: RoaringBitmap { ids des « doit » }
```

Un événement neutre n'est dans **aucun** bitmap → coût zéro, comme voulu par D2.
Et « quels événements sont niés ? » se lit **directement** — le bitmap est sa
propre réponse, c'est l'index gratuit dont parlait le cadrage.

Pour les attributs à **plusieurs valeurs** (temps : passé/présent/futur), soit un
bitmap par valeur, soit une colonne `(id, u8)` (cf. cours à venir sur les colonnes)
— à toi de mesurer ce qui est le plus compact selon la répartition.

---

## 6. Sérialisation

roaring sait s'écrire en octets, compatible avec ton système de persistance :

```rust
let mut octets = Vec::new();
nies.serialize_into(&mut octets).unwrap();     // → Vec<u8>
// ... écrire octets dans le fichier ...

let relu = RoaringBitmap::deserialize_from(&octets[..]).unwrap();
```

Le format sérialisé est **standardisé** (portable entre langages, même format que
Lucene) — un bonus si un jour tu inspectes tes bitmaps avec un autre outil.

---

## 7. Ce qu'il faut retenir

- roaring = ensemble d'entiers compact **et** rapide à intersecter.
- Idéal pour les colonnes booléennes de portée (négation, présence d'attribut).
- Un événement neutre n'est dans aucun bitmap → coût zéro (exactement D2).
- Intersection/union/différence immédiates → « niés ET au passé » gratuit.
- Se sérialise dans un format portable standard.
- **Étape 3, pas avant.**

---

## Références

- **docs.rs/roaring** — l'API Rust
- **roaringbitmap.org** — le format, ses usages, les benchmarks
- Cours 2 §4.2 de ce cursus — le rôle des bitmaps dans l'indexation

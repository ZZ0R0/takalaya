# rkyv — la sérialisation du projet (D18)

> **La bibliothèque de persistance de takalaya, dès l'étape 1** (décision D18). Elle
> sérialise des structures Rust **complexes** (`Vec`, `String`, `HashMap`, structs
> imbriquées) et sait les relire de deux façons : reconstruites et modifiables
> (`from_bytes` — ton pas 9), ou lues **en place dans les octets** sans rien
> reconstruire (`access` — le cache mmap de l'étape 8, B8.3).
>
> Les appels exacts du pas 9 sont aussi dans `roadmap/01-noyau.md` ; tout ce qui suit
> a été **validé par sonde** sur nos types (scratchpad : `archived_probe`, et
> l'implémentation de référence des 24 tests).

---

## 1. Ce que rkyv fait, en une image

```
serde/bincode classique :  octets ──[désérialise, alloue tout]──▶ struct     (reconstruction)
rkyv, mode from_bytes   :  octets ──[valide, alloue]───────────▶ struct     (reconstruction AUSSI,
                                                                             mais format zéro-copie)
rkyv, mode access       :  octets ──[valide, pointe dedans]────▶ &Archived  (RIEN reconstruit)
```

La particularité de rkyv : le format sur disque **est** une disposition mémoire
valide. D'où les deux modes de lecture — et c'est pour le second que D18 l'a choisi :
sérialiser une `HashMap`, c'est **reconstruire sa table en forme contiguë et figée**,
interrogeable telle quelle (`get()` directement dans les octets). C'est le
« réordonnancement d'empreinte mémoire » qui remplace le CSR (D17).

---

## 2. Où il sert dans takalaya

| Usage | Mode | Étape |
|---|---|---|
| `base.rkyv` — le **canonique** : la `Snapshot` plate (comptes purs, déterministe) | `to_bytes` / `from_bytes` | **1** (pas 9), c'est toi maintenant |
| la consolidation : charger → fusionner → réécrire | `from_bytes` (structures **modifiables**) | 8 (B8.2) |
| `base.cache.rkyv` — le **jetable** : la `Memory` archivée entière, ouverture instantanée | `to_bytes` puis mmap + `access` | 8 (B8.3) |

---

## 3. Rendre une struct sérialisable — trois derives (de rkyv, pas de serde)

```rust
use rkyv::{Archive, Deserialize, Serialize};

#[derive(Archive, Serialize, Deserialize)]
struct Snapshot {
    names: Vec<String>,
    sources: Vec<u32>,
    targets: Vec<u32>,
    weights: Vec<u32>,
}
```

- **`Archive`** : génère le type « archivé » (`ArchivedSnapshot`) — la forme lue en place ;
- **`Serialize`** : struct → octets ;
- **`Deserialize`** : archivé → struct reconstruite, possédée, modifiable.

`HashMap` et `HashSet` sont archivables aussi (la `Memory` entière l'est — sonde
`archived_probe`) ; pour le canonique on préfère la `Snapshot` plate : **déterministe**
(deux `save` = les mêmes octets), diffable, minimale.

---

## 4. Écrire — `to_bytes`

```rust
let octets = rkyv::to_bytes::<rkyv::rancor::Error>(&snap)
    .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
std::fs::write(path, &octets).map_err(|e| TakalayaError::Io(e.to_string()))?;
```

`rancor::Error` est le type d'erreur générique de rkyv 0.8 (le paramètre de type est
obligatoire). Les `map_err` rangent chaque échec dans SA variante : la sérialisation
→ `Corrupt`, le disque → `Io`.

---

## 5. Relire, mode reconstruction — `from_bytes` (ton pas 9)

**LE piège d'abord : l'alignement.** rkyv exige que les octets soient alignés sur 16
en mémoire. Un `Vec<u8>` sorti de `std::fs::read` ne l'est **pas forcément** — et
l'échec serait *intermittent* (ça marche neuf fois, ça casse la dixième, selon où
l'allocateur a posé le tampon). On recopie donc systématiquement dans un tampon
aligné avant de lire :

```rust
let raw = std::fs::read(path).map_err(|e| TakalayaError::Io(e.to_string()))?;

let mut aligned = rkyv::util::AlignedVec::<16>::new();
aligned.extend_from_slice(&raw);

let snap = rkyv::from_bytes::<Snapshot, rkyv::rancor::Error>(&aligned)
    .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
```

Deux propriétés à connaître :

- **`from_bytes` valide avant de lire** : un fichier corrompu ou quelconque rend une
  `Err` propre, jamais un plantage ni des données folles — c'est exactement ce que
  t1_11b provoque avec un fichier de texte.
- Le résultat est une **vraie `Snapshot` possédée** : tu la parcours et tu reconstruis
  la base par `intern`/`set` (jamais d'écriture directe — les couches revalident).

---

## 6. Relire, mode zéro-copie — `access` (étape 8)

```rust
let archive = rkyv::access::<ArchivedSnapshot, rkyv::rancor::Error>(&aligned)?;
// archive.names[0] se lit — RIEN n'a été alloué, on pointe dans les octets
```

`archive` vit tant que le tampon vit, en **lecture seule**. Marié à mmap
(cours `02-memmap2`), c'est l'ouverture instantanée d'une base de plusieurs Go :

```rust
let fichier = std::fs::File::open("base.cache.rkyv")?;
let carte = unsafe { memmap2::Mmap::map(&fichier)? };
let archive = rkyv::access::<ArchivedMemory, rkyv::rancor::Error>(&carte)?;
```

Et — validé par la sonde `archived_probe` — **les `HashMap` archivées s'interrogent
en place** : `archive.nodes.get(&id)` fonctionne directement dans le fichier mappé.
C'est le mécanisme d'échelle de B8.3, qui a remplacé le CSR (D17). Attention aux
**types archivés** : les entiers y sont des `u32_le` (`.to_native()` pour comparer),
`ArchivedVec` ≠ `Vec` — lisibles, pas interchangeables. La vue archivée reste
interne ; l'API publique ne les expose jamais.

---

## 7. Ce qu'il faut retenir

- **rkyv partout, dès l'étape 1** (D18) — le pas 9, c'est `to_bytes` + `from_bytes`.
- Toujours `AlignedVec::<16>` entre `fs::read` et `from_bytes` — l'échec d'alignement
  est intermittent, le pire genre de bug.
- `from_bytes` **valide** : fichier pourri → `Err(Corrupt)`, pas de plantage.
- Le canonique est une `Snapshot` **plate et triée** (déterminisme) ; la forme
  archivée complète est le **cache** de l'étape 8, lue en place via mmap.
- Deux familles de types après `access` : normaux et `ArchivedX` — ne jamais laisser
  les archivés fuir dans l'API.

*(Historique : ce cours recommandait bytemuck pour l'étape 1 et rkyv pour l'échelle —
c'était avant D17/D18. Le CSR est abandonné, bytemuck avec lui ; rkyv couvre tout.)*

---

## Références

- **rkyv.org** — le guide officiel (« The rkyv book »)
- **docs.rs/rkyv/0.8** — l'API exacte (0.7 → 0.8 a beaucoup changé ; nous : 0.8.18)
- `SPECS-A-CADRER.md` **D18** (canonique), **D17** (forme archivée), **D38.5** (le
  pmi n'entre jamais dans le canonique) ; `roadmap/01-noyau.md` pas 9 ;
  `roadmap/08-magasins-echelle.md` B8.3.

---

## 8. Mesures du 04/09/2026 — ce que la forme archivée vaut vraiment

Banc : `rkyv-bench/perf_rkyv.rs` (copie jetable du crate), base de T1.18 (100 000
notions, 2 M liens, 20 par notion), 200 000 lectures `weight` sur des liens existants,
en `--release`, un seul thread. Les nombres bougent de ±30 % d'un run à l'autre
(machine partagée) ; les **rapports** sont stables.

**Le fichier de `save` (Takalaya entière, avec pmi/depth/inbound/compteurs) :**

| | Takalaya entière (le code actuel) | Snapshot plate (roadmap) |
|---|---|---|
| taille | **68,9 Mo** (×4,3 la charge nue cible+compte = 16 Mo) | 24,8 Mo (×1,55) |
| écriture | 0,31 s | 0,14 s construction + 0,03 s écriture |
| **même base → mêmes octets, d'un processus à l'autre** | **NON** (ordre interne des HashMap) | OUI |
| rechargement modifiable | **0,45 s** (`from_bytes`) | 1,87 s (`from_bytes` 0,03 s + rejeu `replace` 1,85 s) |
| lisible en place (`access`) | **OUI, avec index** : `nodes.get(id)` direct | oui, mais sans index (recherche dans 2 M lignes) |

**Les trois chemins de lecture, même fichier :**

| chemin | ouverture | RSS avant lecture | lecture par id | par nom |
|---|---|---|---|---|
| base vivante (std HashMap) | — | 122 Mo | 328 ns | 766 ns |
| A. `from_bytes` (le `load` actuel) | 457 ms | +100 Mo | 328 ns | 805 ns |
| B. `fs::read` + `access` validé | 23 ms (bytecheck) / **50 ns** non validé | +66 Mo (le fichier) | **147 ns** | 484 ns |
| C. `mmap` + `access_unchecked` | **26 µs** | **+0 Mo** (+64 Mo une fois tout touché) | 184 ns froid / 146 ns chaud | — |

À 1 M de notions / 20 M de liens (689 Mo) les rapports tiennent : A = 2,1 s, C = 21 µs,
lecture 295 ns vivante contre 128 ns archivée, validation bytecheck complète 133 ms.

**D'où vient l'avantage de l'archive en lecture ?** Surtout de la **fonction de
hachage**, pas de la disposition : std `HashMap` utilise SipHash (87 ns par `get` sur
2 M d'entiers), rkyv archive avec un hachage rapide ; `FxHashMap` (crate `rustc-hash`)
sur la base vivante donne **23 ns** par `get`. Le même crate avec `FxHashMap` à la place
de `HashMap` dans `memory.rs` (deux lignes, les derives rkyv passent, contrat 20/20) :
lecture par id **95 ns** (3,5× plus vite, plus vite que l'archive), `closests` 39 µs
(contre 65–98), ingestion 1,13 s (contre 1,4–2,2). 🔸 proposé (D41), à trancher.

**Ce qu'il faut en retenir :**
- La forme archivée du fichier actuel **est** déjà le cache de l'étape 8 : mmap +
  `access_unchecked` l'ouvre en 26 µs sans RAM, avec `nodes.get(id)` en place. Pas
  besoin d'un second format.
- Ce qui coûte, c'est `from_bytes` (reconstruire) — obligatoire tant qu'on veut
  **modifier**. Les calques (D39/D40) sont exactement la réponse : base archivée
  immuable + deltas vivants.
- `access` validé coûte ~0,3 ms/Mo (bytecheck parcourt tout) ; `access_unchecked` est
  gratuit mais suppose un fichier de confiance — le cache jetable, écrit par nous.
- La Snapshot ne garde que deux mérites : le déterminisme octet à octet et 2,8× moins
  d'octets. Elle devient un **format d'export/diff** si on en a besoin, pas le fichier
  de travail.

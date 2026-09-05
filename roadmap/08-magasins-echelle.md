# ÉTAPE 8 — Les calques, la nuit, l'échelle

> **Restructurée le 4 septembre 2026** (D39/D40, D17, D18 bis, D49, D50 ; référence :
> `../REALISATION-FINALE.md` §3.4, §4 ; SPEC 5.11).

**Objectif :** la mémoire courte comme **piles de deltas** sur une base gelée (les
calques) ; la **nuit** — consolidation, alias, PMI, similaires, schémas, exceptions,
motifs — comme des calques dérivés jetables ; l'**échelle** par la forme archivée (mmap).
La thèse en miniature : *on ouvre un calque « document », on l'édite, on le jette :
la base n'a jamais bougé ; la nuit, les schémas apparaissent, avec leurs preuves.*

**Le contrat, c'est les tests** : `code/tests/layers.rs` (T8.1–T8.13) et
`code/tests/night.rs` (T8.14–T8.19). Étapes 1–5, 7 vertes, inchangées : **le code de
`Memory` ne bouge pas** à cette étape — on l'enveloppe, on le lit, on le gèle.

| Commande | Quoi |
|---|---|
| `cargo test --test layers` · `--test night` | les tests de l'étape |
| `cargo test --release --test layers -- --ignored` | T8.7, T8.12, T8.19 |

**Prérequis :** étape 4 (timecode, provenance), étape 5 (`fill` lit les calques de nuit).

---

## L'architecture — une base gelée, des deltas, une vue qui plie

```
   jour                                              nuit
   ────                                              ────
   View { frozen: [Arc<Layer>…], open: Option<Layer> }     consolidate(calques promus) → base neuve
        │ lecture = PLI : sommer les adds en descendant,      alias → pmi → similaires → schémas
        │ s'arrêter au premier sets                              → exceptions → motifs  (six Layers)
        ▼                                                     bascule : Arc échangé, les lecteurs ne s'arrêtent pas
   Layer { adds: Memory, sets: Memory }   ← DEUX Memory ordinaires : machinerie unique
        │
        ▼
   base : Arc<Memory>  ou  mmap + access (la forme archivée, lecture seule, 26 µs)
```

- **Inscriptible = une position, pas un attribut** (D40) : le seul `&mut` d'un contexte
  est son `open` ; `freeze(layer) -> Arc<Layer>` **consomme** — écrire après ne compile pas.
- **`sets` en plus d'`adds`** : les comptes sont `u32` — un delta ne peut pas *baisser*
  une valeur du dessous (`corde 12 400 → 0` exigerait −12 400). `accumulate` écrit dans
  `adds`, `replace` dans `sets`.
- **La nuit écrit des calques comme le jour** : un flottant dérivé (`pmi`, `confidence`)
  ne va jamais dans la base ; un schéma est un composé dans un `Layer` jetable.
- **L'échelle sans CSR** (D17) : `save` archive déjà `Takalaya` entière ; mmap +
  `rkyv::access_unchecked` l'ouvre en 26 µs, sans RAM, avec `nodes.get(id)` en place
  (mesuré, cours rkyv §8). Deux fichiers : le canonique (D18 bis A, le fichier de
  travail) et — si mesuré utile — un export `Snapshot` diffable (étape 9).

## L'objet en mémoire, avec des valeurs

Le cas chiffré de SPEC 5.11.3 :

```
base            :  guitare →assoc→ corde 12 400
v1 (gelé)       :  adds { guitare → corde +3, guitare → luthier +2 }
v2 (gelé)       :  sets { guitare → luthier = 0 }
v3 (ouvert)     :  adds { guitare → micro +1 }

vue [base, v1, v2, v3] :  corde 12 403 · luthier 0 · micro 1
```

`luthier` : v3 n'a rien, v2 a un `sets` → **stop** : 0 (le `+2` de v1 est masqué).
`corde` : aucun `sets` → base + tous les `adds` = 12 403.

---

## Pas 1 — `layer.rs` : `Layer`, `View`, `freeze`, et le pli

```rust
pub struct Layer { pub adds: Memory, pub sets: Memory }
pub struct View  { frozen: Vec<Arc<Layer>>, open: Option<Layer> }
pub fn freeze(layer: Layer) -> Arc<Layer> { Arc::new(layer) }
```

- `View::weight(s, r, t)` : parcourir `open` puis `frozen` **du haut vers le bas** :
  accumuler les `adds` ; au premier `sets` qui a `(s, r, t)` → rendre `sets + accumulé` ;
  sinon `base + accumulé`. `links` fusionne par cible avec la même règle ; `closests`
  tourne sur la vue fusionnée (un voisin commun apporté par un calque compte) ;
  `matching` = intersection des tranches `in` **réunies** par calque.
- `View` implémente le **trait de lecture** `Read` que `walk.rs` accepte (`Memory`
  l'implémente aussi — un `impl` par méthode publique, mécanique).
- Écriture : `View::accumulate` → `open.adds` ; `View::replace` → `open.sets` ;
  `View::compound` → `open.adds` (l'`IdSpace` partagé, D48 ; `find` consulte l'ouvert
  puis les gelés puis la base) ; la nuit écrit ses arêtes dans la famille `DERIVE`.
- Chaînes de versions : `freeze(open)` poussé dans `frozen`, rouvrir ; rembobiner =
  `open = None`.

**Piège :** ne duplique jamais la base dans un calque (tout l'intérêt est le delta), et
ne « débloque » jamais un gelé — `Arc::get_mut` est interdit ici ; si tu en as besoin,
c'est que tu voulais la consolidation.

**Vert quand :** `t8_01` (le cas chiffré : `corde 12 403`, `luthier 0`, `micro 1`),
`t8_02` (rembobiner : `micro` disparaît, la base n'a pas bougé), `t8_03` (un `adds{luthier
+5}` **au-dessus** du `sets` → 5), `t8_04` (deux calques ouverts sur la même base ne se
voient pas), `t8_05` (`closests` sur la vue), `t8_06` (doc-test `compile_fail` : écrire
après `freeze` ne compile pas), `t8_07` en release (vue à 3 étages : lecture < 3× la simple).

---

## Pas 2 — `layer.rs` : la consolidation, hash-consing compris

`consolidate(layers: &[Arc<Layer>]) -> Layer` : rejouer les deltas dans l'ordre du pli
en **un** calque équivalent — via `accumulate`/`set`/`compound`, les fonctions
existantes. `consolidate_into_base(base: &Memory, layers) -> Memory` : la même chose
dans une base neuve, puis **bascule** du pointeur (`Arc` échangé atomiquement — la
construction se fait hors verrou, les lecteurs de l'ancienne base ne s'arrêtent jamais).

**Le hash-consing à la consolidation** (D50 #0) : deux composés de même squelette nés
dans deux calques (deux contextes en parallèle) → **un** id dans la base neuve (le plus
petit), `count` sommés, `occurrences` réunies, et l'autre id → `alias`. Puis les
`Adj::Large` redeviennent `Small` (triées) — le gel.

Sert à : tasser une chaîne de versions ; matérialiser un agrégat ; la passe nocturne.
**Quels** calques promouvoir est une politique Cortex (SPEC 5.7.3) ; takalaya reçoit la liste.

**Vert quand :** `t8_08` (consolider [v1, v2] ≡ la vue [v1, v2] sur 1 000 arêtes tirées,
masques compris), `t8_09` (un composé dit en calque, versé dans la base → fusionné au
squelette existant, compte additionné, `seen.dernier` mis à jour), `t8_10` (pendant une
consolidation lente simulée, un fil lit l'ancienne base sans attendre ; après bascule il
voit la neuve), `t8_11` (conflit de `sets` entre frères : l'ordre de la liste décide et
`consolidate` **signale**), **`t8_14`** (deux `Layer` ouverts créent `eat{cat, mouse}`
chacun → un id, `count` 2, occurrences réunies).

---

## Pas 3 — `night.rs` : `alias`, `pmi`, `similaires`

- **`alias`** (D49) : `s(a, b)` = `closests` harmonique **sur les PMI**, par rôle,
  normalisé ; fusion si `≥ 0,9` dans les deux sens et (même langue d'étiquettes, ou une
  ancre commune — nombre, nom propre, identifiant) ; scission si les étiquettes d'une
  autre langue partitionnent le profil en amas de `s ≤ 0,1`. Écrit `alias: FxHashMap
  <NodeId, NodeId>` dans son `Layer`. Le jour, `Takalaya::resolve(id)` à l'entrée de
  chaque lecture ; la nuit suivante fusionne physiquement et **réempreinte** les
  composés touchés.
- **`pmi`** : `global_pmi_update` (B10.3), sur la base neuve.
- **`similaires`** : 50 par notion, par rôle, sur les PMI ; écrit `a →≈→ b` (compte
  ⌊1000·s⌋) dans la famille **`DERIVE`** ; `rayon::par_iter` sur les notions — les lectures sont `&self`, aucune
  signature ne change.

**Vert quand :** `t8_18` (deux notions de profils identiques → `resolve` les confond le
jour ; après la nuit, un seul nœud, comptes sommés, composés réempreints) ; et le
mini-test : `similaires` de `renard` contient `chat` avec `s ≥ 0,5` sur la base de
REALISATION §2.8.5.

---

## Pas 4 — `night.rs` : `schémas`, `exceptions`, `motifs`

L'algorithme de `REALISATION-FINALE.md` §4.2, en clair :

1. `parents(x)` = `links(x, is_a)` de PMI ≥ 1,0, 3 max ; pour un groupe : sa tête ;
   chaîne bornée à 3.
2. Pour chaque tête `v` (en parallèle) : `I = occurrences[KIND](v)`. Pour chaque instance
   `c` : les 4 rôles les plus fréquents de `v` ; pour chaque rôle la chaîne
   `[pᵢ, parents…]` ; le produit (≤ 256, ~16) ; pour chaque candidat `S` ayant au moins
   une classe : `num[S] += count(c)`, `support[S] += 1`, `denom[v, rᵢ, aᵢ] += count(c)`.
3. Garder `support ≥ 3` ; `cov(S) = num[S] / minᵢ denom[v, rᵢ, aᵢ]`.
4. Écrire dans le `Layer` : `compound(S, num)` — le hash-consing dédoublonne —,
   `confidence[S] = cov`, `S →instance→ c` pour les 8 instances les plus fortes.
5. **`exceptions`** : pour chaque `S` de `cov ≥ 0,5`, chaque composé **nié** `n` dont le
   participant est `is_a` la classe (≤ 3) et dont les autres parties passent
   `matching` → `x →exception→ S`.
6. **`motifs`** : 1 000 composés de premier plan de `count ≥ 2` ; masquer une partie ;
   pour chaque motif (~20, ≤ 3 pas) produire les candidats par `fill` restreint à ce
   motif ; `confiance[motif, tête] = réussites / tentatives` → `set_motif`.

**Piège :** l'**ordre** — `alias` avant `pmi` avant `similaires` avant `schémas` : chaque
travail suppose les précédents ; la seconde nuit affine.

**Vert quand :** `t8_15` (M1 : 12 événements carnivore/rongeur dans 1 000 de bruit → le
schéma `manger{carnivore, rongeur}` avec `support` 12 ; **aucun** schéma de support ≥ 3
sur le bruit), `t8_16` (`voler{[oiseau]}` + `voler{pingouin, polarité: non}` →
`pingouin →exception→ …`), `t8_17` (M3 : masquer le patient de 100 instances → ≥ 60 %
retrouvés au premier rang par `(is_a↑1, kind)`).

---

## Pas 5 — `store.rs` : l'échelle — mmap et la forme archivée (D17)

- `open_archived(path) -> ArchivedView` : `memmap2::Mmap` + `rkyv::access_unchecked`
  (le fichier est le nôtre ; `access` validé coûte ~0,3 ms/Mo — à faire une fois après
  un `save`, pas à chaque ouverture). `ArchivedView` implémente le trait `Read` — les
  types archivés (`u32_le`) restent internes.
- La `View` du jour = `ArchivedView` en base + les calques vivants. `Symbols` par
  langue : un fichier par `LangId`, mappé à la demande.
- `⬜` la compaction des petits nœuds (2–6 parties : `Vec` trié au lieu de deux
  `HashMap`) — **seulement si T8.12 le réclame**, derrière la même API.

**Vert quand :** `t8_12` en release (ouverture d'une base de 2 M liens < 10 ms ; les
T1.x rejoués sur la vue archivée donnent les mêmes lectures), `t8_13` (fichier absent ou
périmé → `load` puis `save`), `t8_19` en release (la nuit complète sur 1 M d'événements
< 10 min sur 16 cœurs). **L'étape 8 est finie.**

---

## Fin d'étape

- [ ] `layers` 13/13 · `night` 6/6 · perfs en release · étapes 1–7 vertes
- [ ] `SPECS-A-CADRER.md` : les `🔸` de D40.8 tranchés (conflits de `sets`, profondeur)
      → D31/D32 ; D49/D50 « codées » ; les seuils mesurés notés (SPEC 8.1 #27)
- [ ] **commit + push, deux dépôts.**

---

## La concurrence, résumée (D39/D40)

| Magasin | Qui écrit | Qui lit | Mécanisme |
|---|---|---|---|
| base, le jour | personne | N fils | `Arc<Memory>` ou mmap — zéro verrou |
| calque ouvert | son contexte (1 écrivain) | le raisonneur du même contexte | possession `&mut` |
| calques gelés | personne, jamais | toutes les vues | `Arc<Layer>` |
| `Symbols` + `IdSpace` | tout contexte, sur mot **nouveau** / id neuf | tous | `RwLock<Symbols>` append-only ; `AtomicU32` |
| la nuit | la consolidation, hors ligne | les lecteurs, sur l'ancienne base | construire à côté, bascule atomique |

Les contraintes qui rendent ça possible sont tenues depuis l'étape 1 : lectures
`&self`, écritures `&mut self`, aucune mutabilité intérieure hors `IdSpace`, aucune
horloge dans le stockage. Le vocabulaire : *calque* = deux `Memory` de deltas ; *vue* =
la pile qu'un contexte lit ; *pli* = la lecture du haut vers le bas ; *gel* = `Arc`,
définitif ; *nuit* = six calques dérivés dans l'ordre.

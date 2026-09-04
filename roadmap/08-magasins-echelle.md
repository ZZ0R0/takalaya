# ÉTAPE 8 — Les calques, la consolidation, l'échelle

**Objectif :** le système multi-calques (D39/D40, SPEC 5.11) — la mémoire courte comme
piles de deltas sur une base gelée ; la consolidation, même mécanique à tous les
étages, avec bascule sans interruption ; l'échelle par la **forme archivée** (D17 : le
CSR est abandonné).

**Prérequis :** étape 4 verte (timecode, provenance) ; étape 2 (dédup par squelette).

**Exercice de l'étape :** charger Wikipédia entier ; ouvrir un calque « document »,
l'éditer (dont un écrasement à 0 d'un lien de la base) ; geler, rouvrir, rembobiner ;
une vue projet plie deux documents ; consolider pendant que des lecteurs lisent ;
éteindre/rallumer → identique en secondes.

---

## B8.1 — `Layer` et `View` : le calque et le pli (D40)

**Ce que c'est.** Un calque = **deux `Memory` ordinaires** (machinerie unique) ; une
vue = la pile qu'un contexte lit, avec **au plus un** calque ouvert — le sien :

```rust
pub struct Layer { pub adds: Memory, pub sets: Memory }

pub struct View {
    frozen: Vec<Arc<Layer>>,    // gelés, partagés — Arc : &mut inobtenable par le type
    open:   Option<Layer>,      // l'unique endroit inscriptible du contexte
}

pub fn freeze(layer: Layer) -> Arc<Layer>   // CONSOMME — après, écrire ne compile plus
```

Pourquoi `sets` en plus d'`adds` : les comptes sont `u32` (D38) — un delta additif ne
peut pas **baisser** une valeur du dessous (`corde 12 400` → 0 exigerait −12 400).
`accumulate` à travers la vue écrit dans `adds` ; `replace` dans `sets`.

**La lecture = le pli, du haut vers le bas** (SPEC 5.11.3) : sommer les `adds` en
descendant ; au premier `sets`, s'arrêter — sa valeur + les `adds` du dessus ; sinon
base + tous les `adds`. `links` fusionne par cible avec la même règle ; `closest`
tourne sur la vue fusionnée. `View` implémente le **même trait de lecture** que
`Memory` — `walk.rs` accepte les deux.

**Les chaînes de versions** : nouvelle version = `freeze(open)` poussé dans `frozen`,
puis rouvrir ; rembobiner = `open = None` ; auditer = une vue tronquée à vN ; tasser =
B8.2 sur la chaîne.

**Validation — `tests/layers.rs` :**
- **T8.1** le cas chiffré de SPEC 5.11.3 : base `corde 12 400` ; v1 `adds{corde +3,
  luthier +2}` ; v2 `sets{luthier = 0}` ; v3 ouvert `adds{micro +1}` → vue :
  `corde 12 403`, `luthier 0`, `micro 1`.
- **T8.2** rembobiner : jeter v3 → `micro` disparaît ; la base n'a jamais bougé.
- **T8.3** le masque : `sets` en v2 cache le `+2` de v1 mais pas les `adds` posés
  **au-dessus** de lui (un `adds{luthier +5}` en v3 → vue `luthier 5`).
- **T8.4** deux calques ouverts sur la même base (deux contextes) ne se voient pas.
- **T8.5** `closest` sur la vue : un voisin commun apporté par un calque compte.
- **T8.6** le gel est définitif — pas un test à l'exécution : un doc-test
  `compile_fail` montre qu'écrire après `freeze` **ne compile pas**.
- **T8.7** le prix du pli : vue à 3 étages, lecture < 3× la lecture simple (perf,
  `#[ignore]`).

**Piège.** Ne duplique jamais la base dans un calque (tout l'intérêt est le delta), et
ne « débloque » jamais un gelé (`Arc::get_mut` est interdit ici — si tu en as besoin,
c'est que tu voulais la consolidation).

---

## B8.2 — La consolidation : une seule mécanique, tous les étages

**Ce que c'est.** `consolidate(layers: &[Arc<Layer>]) -> Layer` : rejouer les deltas
d'une liste, dans l'ordre du pli, en **un** calque équivalent — via `accumulate`/`set`,
les fonctions existantes. La même fonction sert à :

1. **tasser** une chaîne de versions (v1..vN → un gelé) ;
2. **matérialiser** un agrégat (un projet) quand le pli devient trop profond ;
3. **la passe nocturne** : rejouer les calques promus dans une **base neuve**
   (`consolidate_into_base(&Memory, …) -> Memory` — dédup par squelette, comptes
   additionnés, timecode/provenance mis à jour), **recalculer `Edge.pmi` sur toutes les arêtes**
   (D38.5 : le cache vit dans l'arête ; il voyage dans le fichier cache de B8.3 —
   jamais dans le canonique), puis **basculer le pointeur**
   (`Arc` échangé atomiquement) — la construction se fait hors verrou, les lecteurs
   de l'ancienne base ne s'arrêtent jamais.

**Validation :**
- **T8.8** consolider [v1, v2] ≡ la vue [v1, v2] : mêmes lectures sur 1 000 arêtes
  tirées (dont des masques).
- **T8.9** un chemin dit en calque (compte 1), versé dans la base → fusionné au
  squelette existant, compte additionné, `seen.dernier` mis à jour.
- **T8.10** pendant une consolidation lente (simulée), un fil lecteur lit l'ancienne
  base sans attendre ; après bascule, il voit la neuve.
- **T8.11** conflit de `sets` entre frères (`🔸` D40.8) : l'ordre de la liste décide,
  et `consolidate` **signale** le conflit (liste des arêtes doublement écrasées).

**Piège.** **Quels** calques promouvoir est une politique Cortex (5.7.3) ; takalaya
reçoit la liste. Et `Symbols` est le seul point d'écriture partagée entre contextes
(D40.7) : `RwLock<Symbols>`, verrou pris à l'apparition d'un mot **nouveau** seulement.

---

## B8.3 — L'échelle : la forme archivée (D17 — le CSR est abandonné)

**Ce que c'est.** Le réordonnancement d'empreinte mémoire, sans CSR : **sérialiser la
`Memory`, c'est reconstruire ses tables en une forme contiguë** (la table de hachage
archivée de rkyv), et `rkyv::access` + mmap la lisent **en place**, sans
reconstruction. Vérifié par sonde le 01/09 (`archived_probe`, scratchpad) avec nos
types exacts.

**Les deux fichiers, deux rôles :**
- `base.rkyv` — le **canonique** : le `Snapshot` plat trié de l'étape 1 (D18),
  déterministe (deux `save` = mêmes octets), diffable, versionnable ;
- `base.cache.rkyv` — le **jetable** : la `Memory` archivée entière, reconstruite à
  chaque consolidation, ouverte par mmap au démarrage — lecture immédiate.

**Ce que ça change dans le code.** `#[derive(Archive, …)]` sur `Memory`/`Node`/`Edge` ;
`save_cache(&self, path)` ; `open_cache(path) -> ArchivedView` (mmap + `access`), qui
implémente le même trait de lecture que `Memory`/`View` — les types archivés
(`u32_le`) restent internes.

**Validation :**
- **T8.12** ouverture du cache d'une base de 2 M liens < 10 ms ; lectures identiques à
  la base vivante (T1.x rejoués sur la vue archivée).
- **T8.13** cache absent ou périmé → retomber sur le canonique (`load`), reconstruire.

**Piège.** La forme archivée est en **lecture seule** — parfait pour la base du jour ;
toute écriture passe par un calque, la nuit reconstruit. Ne mute jamais l'archive.

---

## B8.4 — La nuit : les calques dérivés, dans l'ordre (D50)

**Ce que c'est.** Six travaux, chacun lit la base gelée et écrit un `Layer` jetable
(`REALISATION-FINALE.md` §4). L'ordre est un invariant : chaque travail suppose les
précédents.

0. **consolidation** (B8.2) — avec le **hash-consing** : en fusionnant deux calques, deux
   composés de même squelette (nés en parallèle dans deux contextes) deviennent un alias
   + une somme de comptes + une réunion d'occurrences ; les `Occurrences::Open` deviennent
   `Frozen` (triées) au gel ;
1. **alias** — fusions (`s ≥ 0,9` dans les deux sens + même langue ou une ancre) et
   scissions ; le jour, `resolve(id)` dans la façade ; la nuit suivante fusionne
   physiquement et **réempreinte** les composés touchés (D49) ;
2. **pmi** — `global_pmi_update` (B10.3) ;
3. **similaires** — `closests` harmonique **sur les PMI**, par rôle, 50 par notion, écrit
   `a →≈→ b` (compte ⌊1000·s⌋) ; `rayon::par_iter` sur les notions ;
4. **schémas** — l'algorithme de `REALISATION-FINALE.md` §4.2 (parents = `is_a` de PMI
   ≥ 1,0, 3 max ; chaîne ≤ 3 ; 4 rôles ; support ≥ 3 ; couverture ; 8 instances) ; par
   tête, en parallèle ; `confidence` pour la couverture ;
5. **exceptions** — §4.3 ;
6. **motifs** — la prédiction masquée §4.4 : 1 000 composés, confiance par (motif, tête).

**Validation — `tests/night.rs` :**
- **T8.14** consolidation hash-consing : deux `Layer` ouverts créent `eat{cat, mouse}`
  chacun → après `consolidate`, **un** id, `count` 2, `occurrences` réunies.
- **T8.15** M1 : corpus synthétique — 12 événements `manger{X, Y}` avec `X is_a carnivore`,
  `Y is_a rongeur` parmi 1 000 de bruit → le schéma `manger{carnivore, rongeur}` existe
  dans le calque avec `support` 12 ; **aucun** schéma de support ≥ 3 sur le bruit.
- **T8.16** exceptions : `voler{[oiseau]}` (couverture ≥ 0,5) + `voler{pingouin, polarité:
  non}` → `pingouin →exception→ voler{[oiseau]}`.
- **T8.17** M3 : sur T8.15, masquer le patient de 100 instances → ≥ 60 % retrouvés au
  premier rang par le motif `(is_a↑1, kind)`.
- **T8.18** alias : deux notions de profils identiques (`s ≥ 0,9`) → `resolve` les confond
  le jour ; après la nuit, un seul nœud, comptes sommés, composés réempreints.
- **T8.19** perf (`#[ignore]`, release) : la nuit complète sur 1 M d'événements < 10 min
  sur 16 cœurs.

**Piège.** Un flottant dérivé (`confidence`, `pmi`) ne va **jamais** dans la base : dans
le calque de nuit seulement. Et l'ordre : `similaires` avant `alias` donnerait des
fusions sur des voisinages non encore nettoyés — non, `alias` d'abord, sur le profil brut,
puis `pmi`, puis `similaires` ; la seconde nuit affine.

## La concurrence, résumée (D39/D40)

| Magasin | Qui écrit | Qui lit | Mécanisme |
|---|---|---|---|
| base (longue), le jour | personne | N fils | `Arc<Memory>` ou mmap du cache — zéro verrou |
| calque ouvert (courte) | son contexte (1 écrivain) | le raisonneur du même contexte | possession `&mut` ; `RwLock` sur le petit delta si fils multiples |
| calques gelés | personne, jamais | toutes les vues qui les listent | `Arc<Layer>` |
| `Symbols` | tout contexte, sur mot **nouveau** | tous | `RwLock<Symbols>`, append-only |
| la nuit | la consolidation, hors ligne | les lecteurs, sur l'ancienne base | construire à côté, bascule atomique |

Les contraintes qui rendent ça possible sont tenues depuis l'étape 1 : lectures
`&self`, écritures `&mut self`, aucune mutabilité intérieure, aucune horloge ni état
global dans le stockage.

---

## Fin d'étape

- [ ] `tests/layers.rs` verts (T8.1–T8.13, perf en release) ; commit + push.
- [ ] `tests/night.rs` vert (T8.14–T8.19).
- [ ] `SPECS-A-CADRER.md` : trancher les deux `🔸` de D40.8 (conflits de `sets` —
      confirmé en codant T8.11 ; profondeur d'empilement) → noter D31/D32.

# TAKALAYA — roadmap, brique par brique

> **Rôle de ce dossier.** La feuille de route **déroulable** : tu la lis dans l'ordre
> (`00` → `10`), et chaque fichier te dit quoi construire, dans quel fichier, avec
> quelle signature, quel algorithme, quels tests doivent passer, et le piège à éviter.
>
> **La règle de travail :** *tu écris le code, l'assistant écrit les tests et la marche
> à suivre.* Un pas est fini quand ses tests sont verts. On ne saute pas de pas.
>
> Réécrit le 29 août 2026 après la perte du disque : le code a été **unifié** en trois
> fichiers (ci-dessous), les décisions basiques ont été fixées (`../SPECS-A-CADRER.md`
> partie 6, D11–D20), et l'étape 1 est maintenant une vraie marche à suivre
> (`01-noyau.md`).

`✅` décidé · `🔸` proposé, validé mais à confirmer en codant · `⬜` ouvert

---

## 1. Où est le code, et comment il se lance

```
takalaya/
├── code/
│   ├── Cargo.toml            ← rkyv, rustc-hash, thiserror ; puis rayon + memmap2 (étape 8), pyo3 optionnel (étape 10)
│   ├── src/
│   │   ├── lib.rs            ← la FAÇADE `Takalaya`, en trois couches (D56) : RÉSOUDRE (intern, role, id, vocabulary_id — la seule entrée des chaînes), ÉCRIRE et LIRE par ids, rôle explicite
│   │   ├── ids.rs            ← `IdSpace` : le compteur « prochain numéro libre », un seul pour tout
│   │   ├── symbols.rs        ← les chaînes : une `Language` par langue (labels, by_string, by_len, forms), `Symbols` = langs + of_notion ; bind, denote, candidates, nearest — AGNOSTIQUE : ne crée aucune langue (D55)
│   │   ├── reserved.rs       ← le VOCABULAIRE de la façade (D54) : les 55 réservés, le sens du compte par fonction de famille ; la table 0 `VOCABULARY` et `takes_vocabulary_value` (D55) — AUCUNE famille : leurs numéros sont choisis par le remplisseur et rangés dans la base (D58)
│   │   ├── memory/           ← le graphe en ENTIERS, AGNOSTIQUE (D54) : il reçoit des numéros de famille, jamais un sens :
│   │   │   ├── mod.rs        ←   `Families` et `Layout` (la disposition de la base, sans valeur par défaut — D58), `Memory`, `MemoryError`, `link` (l'unique écriture), le PMI vivant
│   │   │   ├── adj.rs        ←   `Key`, `Edge`, `Adj<V>` — la forme unique de l'arête, les tranches ; `Adj<Edge>` en sortie, `Adj<Count>` en entrée (D57)
│   │   │   ├── nodes.rs      ←   `Node` (out, in, margin), `NodeStore` (dense / creux)
│   │   │   ├── reads.rs      ←   les lectures d'une famille : weight, links, links_all, links_typed, sources, out_count
│   │   │   ├── pmi.rs        ←   la marge, update_pmi, global_pmi_update, closests — sur la famille `layout.families.stats` (D57, D58)
│   │   │   ├── compound.rs   ←   Skeleton, find, insert_compound, projection (dans la famille comptée), matching, depth
│   │   │   ├── columns.rs    ←   numbers, seen, provenance, surface, traits, motifs, confidence
│   │   │   └── tests.rs      ←   les tests unitaires de Memory
│   │   ├── walk.rs           ← étape 5 : step, trace, compare, plan, fill (générique sur `Read`)
│   │   ├── layer.rs          ← étape 8 : le trait `Read`, Layer, View, le pli, la consolidation
│   │   ├── night.rs          ← étape 8 : alias, similaires, schémas, exceptions, motifs
│   │   ├── archive.rs        ← étape 8 : la forme archivée, mmap, lue en place
│   │   ├── export.rs         ← étape 9 : JSON, Snapshot déterministe
│   │   └── python.rs         ← étape 10 : le pont PyO3 (feature `python`)
│   └── tests/                ← le contrat : takalaya.rs (étape 1), roles/compounds (2), reification (3),
│                                scope (4), walk (5), languages (7), layers/night/archived (8), export (9),
│                                pmi + families + python/ (10) — tous écrits et vérifiés sur la référence
├── roadmap/                  ← ce dossier
├── REALISATION-FINALE.md     ← LA RÉFÉRENCE de la forme finale (04/09) : structures, algorithmes, mesures
├── MODELE.md                 ← la forme des objets
├── SPECS-GLOBALES.md         ← ce qu'il faut stocker (objets §2, catalogue §3, opérations §4)
├── SPECS-A-CADRER.md         ← les décisions D1–D52
├── tests/SPECS-TESTS.md      ← la sémantique des tests, en prose
└── cours/                    ← les techniques ; cours/reference/ = l'implémentation de référence, en texte
```

**Révision du 30 août 2026** (après le cadrage Cortex de la réflexion, `SPEC-ARCHITECTURE.md`
2.8, 3.5.11, 3.6, 5.6.9) : `closest` passe au score harmonique (D21) ; les types de
l'utilisateur (`Edge`, `Node`, `Memory`) sont conservés (D22) ; quantités (D23) et
surface (D25) remontent à l'étape 4 ; l'étape 5 devient les primitives de 3.5.11 avec la
table des motifs stockée dans takalaya (D24) ; l'étape 6 est supprimée (D26).

**Vérification du 5 septembre 2026** : les roadmaps **02 à 10 ont été réalisées dans une
copie du crate**, chaque étape testée (118 tests + 9 perfs, `cours/reference/`), puis
réécrites sur ce qui a compilé — derives, signatures, pièges. Les 55 réservés sont posés
dès l'étape 2. Les tests de chaque étape sont installés dans `code/tests/`.

**Révision du 5 septembre 2026 (D51, D52)** : un nœud = deux tables d'arêtes uniformes
`(famille ‖ rôle, cible) → {count, pmi}` ; les familles (structure, profil, nature, dérivé)
sont des tranches ; ni flag ni type ; `resume-in-out-bounds.md` est le résumé validé.

**Révision du 4 septembre 2026 (D42–D50)** : la forme finale est fixée dans
`../REALISATION-FINALE.md` — composé `(tête, parties)` hash-consé, trois tables par nœud
(structure / profil / occurrences), **⚠️ direction inversée** (le composé contient ses
parties), portées comme parties, symboles dédupliqués par la chaîne, calques de nuit
(alias, similaires, schémas, exceptions, motifs). Les étapes 2, 3, 4 sont **réécrites**
contre lui ; 5, 7, 8, 10 amendées. Quand une roadmap et lui divergent, il a raison.

**Révision du 31 août 2026** (D33, D37) : l'architecture en couches est actée — la
struct **`Takalaya`** (dans `lib.rs`) est la **fusion mince** de `Symbols` et `Memory` :
elle traduit chaîne ↔ id, délègue, présente, et **ne valide rien elle-même**. Chaque
couche garde sa porte et porte son enum (`SymbolError` : noms ; `MemoryError` : liens),
fusionnées dans `TakalayaError` par `#[from]` ; les seules erreurs en propre de la
façade sont celles du disque (`Io`, `Corrupt`). **Règle des couches pour toutes les
étapes 2+** : une table en ids et son invariant vivent dans `Memory` (ou `walk.rs`) ;
un nom dans `Symbols` ; la résolution chaîne → id dans `Takalaya`. Les tests du contrat
visent toujours la façade.

**Révision du 5 octobre 2026 (D56).** L'API publique est pensée depuis Cortex : Cortex
**résout** ses mots en ids (`intern`, `role`, `vocabulary_id`, `candidates`), puis **écrit**
et **lit** par ids, le rôle toujours explicite (`accumulate(s, rôle, c, n)`, `event(verbe,
parties)`, `weight(s, rôle, c)`, `weight_all(s, c)`). Plus d'`accumulate` à rôle caché,
plus de paires chaîne/id. Les tests jouent Cortex par les aides de `tests/common/` : un fichier par étape
(`profile.rs` pour le pas 3.4.5, `nature.rs` pour le pas 4, `compound.rs` pour les pas 7–8, puis `reification.rs`, `scope.rs`,
`walk.rs`, `languages.rs`, `export.rs`) ; chaque fichier de test n'inclut que ceux de son étape, et compile dès qu'elle est codée.

**Révision du 17 octobre 2026 (D58).** Les familles appartiennent à la base. Celui qui la remplit choisit, à sa création,
le numéro de chacune des quatre fonctions de famille : `Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2,
derived: 3 })`. Ces numéros sont sauvés dans le `Layout` de la base, et tout le code les y relit, `memory/` comme la façade,
la nuit et le raisonneur ; aucun fichier de `src/` ne nomme une famille. Les tests jouent le remplisseur : `FAMILIES` est
déclaré une fois dans `tests/common/profile.rs`. Toute autre valeur de 0 à 255 est une famille libre, que l'étape 10 sait
écrire et lire.

**Le découpage (6 septembre 2026).** `memory/` est découpé par famille — une famille, un
fichier, un `impl Memory` — parce que les sous-modules voient les champs privés de
`Memory` (définie dans `mod.rs`) : aucun `pub(crate)` à ajouter pour ça, et `mod.rs`
ré-exporte (`pub use adj::Key`…) pour que `takalaya::memory::Key` reste le chemin public.
`IdSpace` a son fichier parce qu'il n'appartient à aucune couche.

**Pourquoi trois fichiers et pas huit, à l'étape 1.** L'ancien `src/` était un banc d'essai
(`generator`, `perfmeter`, `main` de mesure) plus deux briques couplées (`ingestor`
avec un `role` en avance, `database` en CSR non trié) plus deux fichiers morts
(`explorer`, `storage`). Tout ce qui n'était pas une brique de l'étape 1 a été
retiré. Ce qui revient plus tard revient **à son étape** (voir le tableau §3).

**Les commandes, depuis `takalaya/code/` :**

| Commande | Ce qu'elle fait |
|---|---|
| `cargo test --lib` | les tests unitaires **dans** `src/` (10 en fin d'étape 1, 16 en fin d'étape 2) |
| `cargo test --test takalaya` | les 20 tests fonctionnels de `tests/takalaya.rs` (T1.1–T1.17) — puis `--test roles`, `compounds`, `reification`, `scope`, `walk`, `languages`, `layers`, `night`, `archived`, `export`, `pmi`, `families` |
| `cargo test --test takalaya t1_06` | un seul test (préfixe du nom) |
| `cargo test --release --test takalaya -- --ignored` | les 4 tests de performance (T1.18–T1.21) |
| `cargo clippy` | l'analyse statique (rust-analyzer l'utilise aussi, voir `.vscode/settings.json`) |

**rust-analyzer dans VS Code.** Le `Cargo.toml` n'est pas à la racine du dossier
ouvert, donc rust-analyzer ne le trouvait pas. Deux fichiers `.vscode/settings.json`
le lui indiquent : `Cortex/.vscode/` (si tu ouvres `Cortex/`) et `takalaya/.vscode/`
(si tu ouvres `takalaya/`). Si l'analyse ne démarre pas : palette de commandes →
*rust-analyzer: Restart server*.

---

## 2. La forme de chaque brique

Chaque brique de la roadmap est décrite avec le même gabarit :

- **Ce que c'est** — l'objet, avec un exemple à valeurs réelles ;
- **Ce que ça change dans le code** — le fichier, le champ, la signature exacte ;
- **L'algorithme** — en prose numérotée, jusqu'au niveau où tu n'as plus qu'à taper ;
- **Validation** — les tests, par numéro, avec leurs valeurs ;
- **Piège** — l'erreur silencieuse que ce pas attire.

**Chaque fonction est donnée dans un bloc de code à copier** (6 octobre 2026) : sa signature exacte, prise dans la
référence compilée ; au-dessus, en commentaires `///`, *À quoi ça sert*, *Exemple* (des valeurs réelles) et *Ce qu'elle fait*
(les étapes, numérotées quand il y en a plusieurs) ; un corps `todo!()` que tu remplaces. Une ligne `// dans impl Memory`
(ou `View`, `Symbols`…) dit dans quel `impl` la coller ; sans elle, c'est l'`impl Takalaya` du fichier du pas.

Les **noms** de l'API sont fixés (D20) parce que les tests les appellent. La
**représentation interne** est à toi tant que les tests passent.

---

## 3. Le graphe des étapes

```
ÉTAPE 1   noyau lisible/éditable        memory.rs : accumulate, replace, weight, links,
          (01-noyau.md)                 closest, counts, to_text, save/load      ✅ (4 septembre 2026)
   │
ÉTAPE 2   une arête, deux tables        (famille ‖ rôle, cible) → {count, pmi} ; out/in ; 4 familles =
          (02-roles-evenement.md)       4 tranches ; empreinte du squelette ; nature déclarée ; projection ;
                                        matching ; Symbols refondu (D51)          ✅ (21 octobre 2026)
   │
ÉTAPE 3   réification + détours         une partie est un composé ; premier plan = aucune
          (03-reification.md)           occurrence ; cycles impossibles ; détour = partie du groupe   ✅ (24 octobre 2026)
   │
ÉTAPE 4   portée + nombres + traces     polarité/modalité/temps/aspect/quant = PARTIES vers des
          (04-portee-traces.md)         notions réservées ; nombres = nœuds + numeric ; traits,
                                        seen, provenance, surface = colonnes par composé (et langue)   ✅ (25 octobre 2026)
   │
ÉTAPE 5   parcours (raisonneur)         chemins partiels, step (Follow/Closest/Diffuse/Compare),
          (05-parcours.md)              trace, table des motifs, plan en arbre — primitives, pas politique   ✅ (25 octobre 2026)
   │
   ├── PONT PYTHON (étape 10, pas 3 — avancé ici par D59)                                   ✅ (25 octobre 2026)
   │
ÉTAPE 6   (supprimée le 30/08/2026)     les schémas sont lus, pas induits — SPEC 2.8
          (06-hauteur-abstraction.md)
   │
ÉTAPE 7   les langues (dont le son)     intern_in, denote, candidates, nearest, formes, sounds_like      ✅ (25 octobre 2026)
          (07-aspect-phonetique.md)
   │
ÉTAPE 8   calques + échelle             Layer (adds+sets) / View / freeze (D40) ; consolidation
          (08-magasins-echelle.md)      à tous les étages + bascule ; forme archivée mmap (D17)         ✅ (25 octobre 2026)
   │
ÉTAPE 9   export                        voisinage k sauts ; trace ordonnée ; JSON                        ✅ (25 octobre 2026)
          (09-export.md)
   │
ÉTAPE 10  intégration Cortex            pas 1 PMI vivant ✅, pas 2 familles libres ✅, pas 3 PyO3 ✅ (25 octobre 2026) ;
          (10-integration-cortex.md)    pas 4 : la bascule du POC sur takalaya ✅ (25 octobre 2026, poc/penser.py sur .rkyv)
                                        — LA ROADMAP TAKALAYA V2 EST FINIE ; la suite est côté Cortex (PLAN-INTELLECT §7.4)
   │
ÉTAPE 11  les calques imbriqués (V3)    clé élargie (F6), calque = nœud (F1, F8), portée et rang (F2, F5), schémas et règles
          (11-calques-imbriques.md)     (F3, F4), versions posées et rendu (F10, F7), comptes par sous-arbre, archive, pont
                                        (F9, F11) — V3.md, D61–D73                                      ✅ (27 octobre 2026)
                                        pas 7 : l'occurrence `octet` (D74), la portée réglée par le schéma
                                        (D75), avant le branchement de l'analyseur Python               ✅ (27 octobre 2026)
                                        pas 8 : la nature dans l'identité d'une entrée de schéma (D76) ✅,
                                        l'arbre suit le texte après fold_into (D78) ✅ ; D77 (règle réflexive)
                                        abandonné, remplacé par :
                                        pas 9 à 12 : la règle est un nœud, types et rôles sont des calques,
                                        l'héritage, les offices, 38 réservés, la prose en données (D79–D86) ✅
                                        (28 octobre 2026)
   │
ÉTAPE 12  le plan 1 d'optimisation      base à moyeux (MOY.1–MOY.4), gel des tables (D92), la nuit aux k
          (12-optimisation.md)          meilleurs et sans copie (D93, D94), lectures limitées (D95), pli
                                        par plage (D96), profil dist (D97), save / load (D98), GIL (D99),
                                        occurrence_in (D100), lots (D101), matching (D102), allocateur (D103) ✅ (28 octobre 2026)
```

Chaque étape ne dépend que de ce qui est au-dessus. **On ne passe à la suivante que
si les tests de la précédente sont verts.**

**Une exception à l'ordre, décidée le 24 octobre 2026 (D59) :** le **pont Python** (étape 10, pas 3) se code **juste après
l'étape 5**, avant les étapes 7, 8 et 9. Cortex est en Python, et la mesure de couverture de `../docs/PLAN-INTELLECT.md` §7
(phases 3 et 4) a besoin d'écrire dans takalaya avant que les langues, les calques et l'export existent. À ce moment, le
pont n'expose que les fonctions des étapes 1 à 5 ; `night`, `accumulate_in_family`… s'y ajoutent à leur étape. Les autres
pas de l'étape 10 (PMI vivant, familles libres, bascule du POC) restent à leur place.

**Ce qui revient, et quand :**

| Retiré du code le 29/08 | Revient à | Sous quelle forme |
|---|---|---|
| `ingestor.rs` (adjacence avec `role`) | étape 1 → 2 | c'est `outgoing` dans `memory.rs` ; le rôle s'ajoute à la clé à l'étape 2 |
| `database.rs` (CSR) | **jamais** | abandonné (D17, 01/09) — l'échelle passe par la forme archivée rkyv |
| `explorer.rs` (BFS, diffusion) | étape 5 | `step()` avec l'opération `Diffuse`, dans `walk.rs` |
| `storage.rs` (mmap) | étape 8 | `open_cache()` — mmap + `rkyv::access` sur la Memory archivée (D17) |
| `generator.rs` + `perfmeter.rs` (bench) | étape 1 | remplacés par les tests `#[ignore]` de `tests/takalaya.rs` (T1.18–T1.21) |
| `pyo3`, `memmap2`, `bytemuck` (Cargo.toml) | étapes 10, 8, 8 | réactivés à leur étape |

---

## 4. Le fil rouge

**La graine (D8) :** un nœud est un **entier** `u32`, jamais couplé à son texte. Les
noms vivent dans `Symbols` et nulle part ailleurs. C'est ce qui rend gratuits, plus
tard : les rôles (une colonne de plus sur la clé), les événements (un id de plus
dans le même espace), le multilingue (plusieurs noms par id), les quantités et la
surface (des colonnes de plus).

**La machinerie unique :** nœuds (entiers) + liens typés + **colonnes creuses**
d'étiquettes (aspect, temps, source, quantité, surface) + une **table des motifs**
(étape 5) + les **calques** (étape 8 : un calque = deux `Memory` de deltas — la
portée de stockage n'est plus une colonne, c'est un calque, D39/D40). Une colonne creuse = une
`HashMap<id, valeur>` où **le défaut n'est jamais stocké**. Chaque étape après la 5
**ajoute une colonne ou un type de lien**, jamais une refonte.

**Ce qui reste `⬜`** (à trancher au moment venu, ne bloque pas) :
- ~~le passage compte → PMI~~ — tranché (D38, 01/09) : takalaya stocke les comptes (`u32`), le PMI est une lecture (avec ses marges, étape 10) ;
- la granularité du timecode et la forme de la provenance (SPECS-GLOBALES §5 #8) — étape 4 ;
- la phonétique, calque séparé ou fusionné à la surface (§5 #9) — étape 7 ;
- la moyenne vs l'histogramme pour une quantité vue plusieurs fois (D23) — étape 4 ;
- CSR / mmap : seulement si la mesure le réclame (D17, D10) — étape 8.

# TAKALAYA et CORTEX — présentation d'ensemble du projet

> **À qui s'adresse ce document.** À un lecteur qui ne connaît rien du projet, en particulier un autre modèle de langage à qui
> on demande d'aider. Il dit ce qu'est le projet, ce qui est décidé, ce qui est codé, et où trouver le détail. Il ne remplace
> pas les documents de référence ; il les résume et y renvoie.
>
> **Mis à jour le 24 octobre 2026.** État : décisions D1 à D58 prises ; étapes 1, 2 et 3 de takalaya codées et vertes.

**Conventions.** `✅` décidé · `🔸` proposé · `⬜` ouvert. Les ids, comptes et sorties donnés en exemple sont ceux de
l'implémentation de référence ou des tests, sauf mention contraire.

---

# 1. Le projet en une page

## 1.1 — Cortex : un modèle découpé en trois parties

Un modèle de langage classique range tout dans un seul bloc de poids : sa façon de raisonner, ce qu'il sait, le contexte de la
conversation. **Cortex** sépare ces trois contenus et donne à chacun une technologie propre (`docs/SPEC-ARCHITECTURE.md` §1) :

| Partie | Contenu | Où elle vit |
|---|---|---|
| **Intellect** | lire le texte, raisonner, rédiger la réponse | VRAM (carte graphique, 16 Go sur une RTX 5070 Ti) |
| **Mémoire court terme** | le contexte de travail : la conversation, le document en cours | VRAM, puis des calques de takalaya (§4.4) |
| **Mémoire longue durée** | le savoir | RAM et disque : c'est **takalaya** |

Le flux visé : l'intellect traduit le texte en structures (qui fait quoi à qui, avec quelle portée), interroge la mémoire,
raisonne sur ce qu'elle rend, puis traduit le résultat en texte. Le texte n'existe qu'aux deux extrémités.

## 1.2 — takalaya : la mémoire longue, lisible et éditable

**takalaya** est une base de données écrite en Rust, dans un dépôt séparé (`takalaya/`). C'est la mémoire longue de Cortex.

**La thèse du projet** : le savoir doit être **lisible et éditable par un humain**. Exemple : la base a compté 3 fois « l'armée
construit » ; un humain lit cette ligne, la corrige à 10 par `replace`, et la réponse suivante change immédiatement, sans
réentraînement. Dans un modèle de langage classique, ce fait est dispersé dans des milliards de poids et ne se corrige pas.

**Pourquoi une base nouvelle** (§8) : il fallait à la fois un graphe lisible où un argument peut être une phrase entière, et une
mesure de proximité entre notions (« lynx ressemble à chat »). Les bases existantes donnent l'un ou l'autre, jamais les deux.

## 1.3 — Comment le travail est organisé

- **L'utilisateur code tout lui-même.** L'assistant (un modèle de langage) écrit les tests qui définissent le contrat, la marche à
  suivre pas à pas (`takalaya/roadmap/`), et une implémentation de référence (`takalaya/cours/reference/*.rs.txt`) qui sert à
  vérifier que la marche à suivre est juste. L'assistant ne livre pas le code du dépôt, sauf demande explicite de correction.
- **Un pas est fini quand ses tests sont verts.** Après chaque pas vert : commit et push des deux dépôts.
- **Chaque décision est consignée** dans `takalaya/SPECS-A-CADRER.md` (D1 à D58), au moment où elle est prise.

---

# 2. Les objets de takalaya

Tout ce qui suit est codé (étapes 1 à 3) sauf mention contraire. Référence : `REALISATION-FINALE.md`, `MODELE.md`.

## 2.1 — Le nœud : un entier, deux tables

Tout ce qui existe dans la base est un **entier** de 32 bits, attribué par un compteur unique (`IdSpace`) à partir de 1 : un mot,
un rôle, une phrase lue, une catégorie. Un nœud n'a ni type ni nom stocké dans le graphe. Il a **deux tables triées** :

- la **table sortante** (`out`) : les arêtes qui partent de lui ;
- la **table entrante** (`r#in`) : le miroir des arêtes qui arrivent sur lui.

Chaque écriture remplit les deux. On lit donc un lien depuis l'une ou l'autre extrémité sans rien parcourir. Exemple : après
« l'armée construit » vu 3 fois, la table sortante d'army contient `(stats, agent, build) → 3`, et la table entrante de build
contient `(stats, agent, army) → 3`.

## 2.2 — L'arête : une clé à trois champs et un compte

Une arête est une **clé** `(famille, rôle, cible)` et une **valeur** :

- **la famille** (un octet) dit à quel usage sert l'arête (§2.3) ;
- **le rôle** est lui-même un nœud : `agent`, `patient`, `est`… Le vocabulaire des relations est ouvert ; créer un rôle, c'est
  créer un entier (`role("agent")`) ;
- **la valeur** est un **compte** entier (`u32`) : le nombre de fois où le lien a été vu. Dans la table sortante, elle porte en
  plus le **PMI** (`f32`), une mesure de « combien ce lien est plus fréquent que le hasard », recalculée par `sleep`. Le miroir de
  la table entrante ne porte que le compte (D57).

Physiquement, la clé a trois champs : `Key { family: u8, role: u32, node: u32 }`, 12 octets (D61, étape 11 ; jusqu'au 27 octobre
2026, famille et rôle tenaient dans un seul `u32`, ce qui bornait l'id d'un rôle à 2²⁴ = 16 777 216). Comme les tables sont triées
par `(famille, rôle, cible)`, « toutes les arêtes d'une famille » et « toutes les cibles d'un rôle » sont des plages contiguës,
trouvées par recherche binaire.

## 2.3 — Les familles : quatre usages, des numéros choisis par la base (D54, D57, D58)

Une famille sépare des arêtes qui n'ont pas le même sens du compte. Il y a quatre **fonctions** de famille :

| Fonction | Ce que dit le compte | Exemple dans la table sortante |
|---|---|---|
| `structure` | l'identité d'un composé (§2.4) : sa tête et ses parties | `(structure, agent, army) → 1` dans le composé 61 |
| `stats` | des occurrences comptées dans le corpus : c'est le **profil** | `(stats, agent, build) → 3` chez army |
| `nature` | une catégorie déclarée, toujours 1 | `(nature, est, verbe) → 1` chez build |
| `derived` | ce qu'a établi la nuit (§4.5), en millièmes de confiance | `(derived, ≈, lynx) → 710` chez chat |

**Le numéro de chaque famille appartient à la base, pas au code (D58).** Celui qui crée la base les choisit :

```rust
let t = Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 });
```

Ces quatre numéros sont rangés dans la base (`Memory.layout.families`), sauvés avec elle, et tout le code les y relit
(`self.families().stats`). Aucune constante de famille n'existe dans le code source. Deux bases remplies pareil, l'une en
`0, 1, 2, 3` et l'autre en `7, 5, 3, 1`, rendent les mêmes réponses (test T10.11). Tout autre octet est une **famille libre**, que
takalaya range et relit sans l'interpréter (étape 10).

**`memory/` ne connaît aucun sens** (D54) : il reçoit des numéros. La seule chose qu'il sait, par le `Layout`, est quelle famille
porte les statistiques (pour entretenir la marge et le PMI) et quelle famille et quel rôle portent l'identité des composés.

## 2.4 — Le composé : une phrase, un groupe, une quantité (D42–D45)

Un **composé** est un nœud qui représente une structure : une tête et des parties, chacune avec son rôle.

```
61 = build{agent: army, patient: dam}            ← « l'armée construit le barrage »
63 = army{attribut: united_states}               ← un groupe nominal
64 = build{agent: 63, patient: dam}              ← une partie peut être un composé
```

- **Sur le disque**, le composé 61 est trois arêtes de famille `structure` dans sa table sortante : `(structure, kind, build) → 1`
  (la tête, avec le compte du composé), `(structure, agent, army) → 1`, `(structure, patient, dam) → 1`. `kind` est le rôle réservé
  qui marque la tête.
- **Le hash-consing** : la même structure donne toujours le même composé. Lire « l'armée construit le barrage » une seconde fois,
  parties dans un autre ordre, retrouve 61 et fait passer son compte à 2. Le composé est retrouvé par son **squelette** (ses clés
  de structure, triées) et l'**empreinte** de ce squelette (un hachage de 64 bits), toujours vérifiée clé à clé ; les rares
  empreintes partagées vont dans une table `collisions`.
- **La projection** (D44) : poser ou relire un composé écrit dans le profil ce qu'il apprend sur ses parties. Pour 64, elle écrit
  `63 →agent→ build` et aussi `army →agent→ build` (la tête du groupe) : on retrouve ainsi « army est agent de build » sans savoir
  qu'il était qualifié.
- **La nature d'un composé se déduit de sa tête** (D52.3) : 61 est un événement parce que build est déclaré `verbe`. Rien n'est
  écrit sur 61.
- **La subsomption** (`matching`) : « quels composés contiennent au moins ces parties ? ». `matching(Some(build), &[(patient, dam)],
  &[], &[])` rend `[61, 64]`, le plus lu d'abord.

## 2.5 — Les étiquettes : deux tables de noms (D48, D55)

Le graphe ne contient que des entiers. Les noms sont dans `Symbols`, une table par langue :

- **la table du vocabulaire** (langue 0) : les noms dont la base a besoin avant tout texte, et les noms de rôles ;
- **la table de la langue des textes**, fixée à la création (`"fr"` dans l'exemple ci-dessus), et d'autres langues à l'étape 7.

« chat » en français et « cat » en anglais sont deux étiquettes du même nœud. Un mot qui a deux sens (« souris » animal et
périphérique) est une étiquette qui dénote deux nœuds, chacun avec son nombre d'emplois. Un composé n'a pas de nom : `render(61)`
l'écrit à partir de son squelette, `build{agent: army, patient: dam}`.

## 2.6 — Les 39 réservés (D84, D87, depuis le 28 octobre 2026)

`new` crée en premier 38 nœuds, aux ids 1 à 38, dans un ordre fixe : le squelette (`kind` = 1, `est` = 2, `réservé`, `notion` = 4,
`composé`, `rôle` = 6, `nombre`), les calques (`calque` = 8, `type` = 9, `schéma`, `dans` = 11, `importe`, `rang`, `octet` = 14), ce
que la nuit écrit (`≈` = 15, `instance`, `exception`), la règle et ses parties (`règle` = 18, `sorte`, `cible`, `au_moins`, `au_plus`,
`pour`), les neuf sortes de règle (`contient` = 24 … `office` = 32), les six offices (`office:négation` = 33 … `office:mesure` = 38),
puis la dixième sorte, `rendu` = 39 (D87 : le gabarit qui écrit un nœud d'un type).
Ce sont les seuls noms qu'une fonction de takalaya écrit ou lit par son id. Le vocabulaire d'un corpus n'y est plus : la prose
(`polarité`, `non`, `is_a`, `verbe`…) est une donnée de `schéma:prose`, créée au premier besoin (ses noms restent dans la table du
vocabulaire) ; Python a `schéma:python`. Le premier mot d'un texte reçoit l'id 40 (39 avant D87, 70 du pas 7 de l'étape 11 au 28 octobre 2026). Une
règle de schéma est un nœud (D79) : `règle{sorte: contient, cible: fonction, dans: fonction}`.

---

# 3. L'API : résoudre, écrire, lire (D56)

**Une chaîne n'entre dans takalaya que par une seule couche.** Toutes les écritures et lectures se font ensuite par ids. La raison,
sur un exemple : « souris » a deux notions (animal 70, périphérique 71). Si `accumulate("souris", …)` prenait une chaîne, la
façade devrait choisir elle-même, sans contexte, et prendrait la plus fréquente en silence. Avec l'API par ids, Cortex demande
`candidates("fr", "souris")` → `[(71, 40), (70, 12)]`, choisit 70 parce que la phrase parle d'un chat, puis écrit avec 70.

| Couche | Entrée → sortie | Fonctions |
|---|---|---|
| **Résoudre** | chaîne → id | `intern`, `id`, `role`, `vocabulary_id`, `candidates`, `intern_in` (étape 7) |
| **Écrire** | ids | `accumulate(source, rôle, cible, n)`, `replace`, `event(verbe, parties)`, `group(nom, parties)`, `compound` |
| **Lire** | ids → ids, comptes | `weight`, `weight_all`, `links`, `links_all`, `pmi`, `closests`, `is`, `members`, `matching`, `find`, `parts`, `head`, `depth`, `top_level` |
| **Afficher** | id → chaîne | `name`, `render`, `to_text` |

Règles :

- **Le rôle est toujours un argument.** `weight(army, agent, build)` lit un rôle ; `weight_all(army, build)` additionne tous les
  rôles ; le nom de la fonction le dit.
- **Un fait lu dans une phrase passe par `event`** (sa projection nourrit le profil) ; **`accumulate` sert aux relations hors
  phrase** (co-occurrence de deux mots, entrée de dictionnaire). Appeler les deux pour la même phrase compterait le fait deux fois.
- **Chaque couche porte ses invariants et son enum d'erreur**, fusionnés dans `TakalayaError` : `Memory(Reflexive)` pour un lien
  d'un nœud vers lui-même, `NotInVocabulary("army")` pour une polarité dont la valeur n'est pas un mot du vocabulaire…

---

# 4. Ce que takalaya sait faire, étape par étape

La construction suit dix étapes (`takalaya/roadmap/00` à `10`), chacune avec un fichier de tests qui en est le contrat.

| Étape | Ce qu'elle ajoute | Tests | État |
|---|---|---|---|
| 1 — le noyau | le profil `source →cible→ compte`, la proximité, la sauvegarde | `takalaya.rs` 20 | `✅` codée |
| 2 — rôles et composés | familles, rôles, natures, réservés, composés, projection, `matching` | `roles.rs` 10, `compounds.rs` 12, unitaires 17 | `✅` codée (21 octobre 2026) |
| 3 — la réification | une partie peut être un composé ; profondeur, premier plan | `reification.rs` 7 | `✅` codée (24 octobre 2026) |
| 4 — la portée | négation, modalité, temps, quantités, date, provenance | `scope.rs` 14 | `✅` codée (25 octobre 2026) |
| 5 — le parcours | les primitives du raisonneur | `walk.rs` 16 | `✅` codée (25 octobre 2026) |
| 6 | supprimée le 30 août 2026 | — | — |
| 7 — les langues | plusieurs langues, formes fléchies, le son | `languages.rs` 6 | `✅` codée (25 octobre 2026) |
| 8 — calques, nuit, échelle | mémoire courte en calques, consolidation nocturne, archive mmap qui porte toute la lecture, plusieurs archives lues comme une base (D60) | `layers.rs`, `night.rs`, `archived.rs` 20 | `✅` codée (25 octobre 2026 ; D60 le 26) |
| 9 — l'export | voisinage et trace en JSON, copie déterministe | `export.rs` 5 | `✅` codée (25 octobre 2026) |
| 10 — l'intégration | PMI en direct, familles libres, pont Python, bascule de Cortex | `pmi.rs` 2, `families.rs` 3, Python 6 | `✅` codée le 25 octobre 2026 sauf le pas 4 (la bascule du POC, côté Cortex : attend `poc/data` et spaCy) |
| 11 — les calques imbriqués (V3) | clé élargie (rôle ≥ 2²⁴), calque = nœud, portée des noms, rang dans le rôle, schémas et règles, versions posées sur un calque, étendues et rendu, comptes par sous-arbre (`V3.md`, D61–D73) ; pas 7 : l'occurrence `octet` (D74), la portée réglée par le schéma (D75) ; pas 8 : la nature dans l'identité d'une entrée de schéma (D76), l'arbre suit le texte après `fold_into` (D78) ; pas 9 à 12 : la règle est un nœud, les types et les rôles sont des calques, l'héritage, les offices, le noyau à 38 réservés, la prose en données (D79–D86) | `calques.rs` 24, `regles.rs` 7 (T11.25–T11.29), Python `test_calques`, `test_occurrences_et_portee`, `test_regles_recette` | `✅` codée (27 octobre 2026 ; pas 9 à 12 le 28) ; la bascule de Cortex sur le nouveau format reste à faire |
| 12 — le plan 1 d'optimisation | base à moyeux pour les mesures ; tables gelées à la sauvegarde (D92) ; la nuit aux k meilleurs, sans copie (D93, D94) ; `closests_top`, `sources_all_top` (D95) ; le pli par plage (D96) ; profil `dist` (D97) ; `save` dans le fichier, `load` sans copie (D98) ; GIL relâché (D99) ; `occurrence_in` (D100) ; écritures par lots au pont (D101) ; `matching` (D102) ; allocateur au choix (D103) (`roadmap/12-optimisation.md`) | `moyeux.rs` (MOY.1–MOY.4, ignorés), T8.24, T8.25, T8.26, T11.34 (ignoré), Python `test_ecritures_par_lots`, `test_gil_relache` | `✅` codée (28 octobre 2026) ; le choix de l'allocateur par défaut proposé (D103) |

L'implémentation de référence passe 129 tests et 9 tests de performance. **Le code du dépôt, au 28 octobre 2026 (étape 12 comprise : 173 tests, 16 de performance ignorés, 13 tests Python),
passait à l'étape 11 166 tests (`cargo test`, pas 9 compris : T11.25 à T11.29), 11 tests de performance (`--release -- --ignored`, T5.21 compris) et 10 tests Python, avec `cargo clippy` sans
avertissement, avec et sans `--features python`.**

## 4.1 — La proximité (étape 1, D21)

Deux notions sont proches si elles pointent vers les mêmes voisins. Chaque voisin commun `v` compte `1/(1/w(a→v) + 1/w(b→v))`
(deux résistances en série), et les voisins communs s'additionnent (en parallèle). Exemple : math → science 2, math → calcul 3,
physique → science 4, physique → calcul 1 ; `closests(math)` rend physique avec 4/3 + 0,75 = 2,083.

## 4.2 — La réification (étape 3)

« Des scientifiques croient que la Terre se réchauffe » donne `w = warm{agent: earth}` et `b = believe{agent: scientists,
patient: w}`. `depth(w)` = 1, `depth(b)` = 0, `top_level(warm)` = `[]`. La question « la Terre se réchauffe-t-elle ? » ne trouve
que des composés enchâssés : la base a stocké que des scientifiques le croient, pas que c'est vrai.

## 4.3 — La portée et les nombres (étape 4, D45)

La négation, la modalité, le temps, l'aspect et la quantification sont des **parties** du composé, vers des valeurs réservées :
« No dog can fly » donne `fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}`. C'est un autre squelette que `fly{agent: dog}`,
donc un autre composé : le graphe n'apprend pas le contraire de ce qu'il lit. « 20 kg » est la quantité `kg{valeur: 20}`, et la
valeur 20,0 est rangée dans une colonne à côté. Les colonnes portent aussi ce qui ne fait pas l'identité : la date de première et
dernière lecture, la provenance, le texte d'origine.

## 4.4 — Le parcours (étape 5)

takalaya fournit des **primitives** ; Cortex décide laquelle appliquer et quand s'arrêter. Exemple : « que chasse un lynx ? » sans
rien de stocké sur lynx et la chasse. `step(Closest)` : lynx → cat ; `step(Follow(agent))` : cat →agent→ hunt. `trace` rend
`[lynx, cat, hunt]` avec les rôles. S'y ajoutent `compare` (`kg{20}` < `kg{50}`), `plan` et `fill` (combler un trou dans une
question). Objectif : un pas en 20 µs.

## 4.5 — Les calques et la nuit (étape 8, D39, D40, D49, D50)

- **Un calque** est une pile de différences posée sur une base gelée. La mémoire courte d'une conversation est un calque : on
  l'ouvre, on y écrit, on lit la base et le calque comme une seule mémoire (une **vue**), puis on le jette ou on le **consolide**
  dans la base. La base n'est jamais écrite pendant la journée.
- **La nuit** calcule ce que la lecture ne calcule pas : les alias (« auto » et « voiture » ont 12 voisins identiques), les
  schémas avec leurs preuves (« carnivore mange rongeur »), les exceptions, les motifs de chemin. Ses résultats vont dans des
  calques jetables (famille `derived`).
- **L'archive** : la base s'ouvre en moins de 10 ms (mesuré : 23 µs pour 687 Mo) et se lit sur place depuis le disque (rkyv + mmap) ; toute
  la lecture de la façade y est (D60), et plusieurs archives se lisent comme une seule base (`Archives`, ids `base << 40 | id`).

---

# 5. La frontière Cortex ↔ takalaya

Décidé dans `docs/SPEC-ARCHITECTURE.md` §5.10 :

- **Cortex crée sa base et choisit ses familles** (D58). Il résout ses mots (désambiguïsation comprise), puis écrit et lit par ids.
- **takalaya fournit le stockage et les primitives** ; la **politique** (quoi chercher, quelle opération ensuite, quand s'arrêter,
  comment formuler la réponse) est dans Cortex.
- **Le pont** est PyO3 (étape 10) : une classe Python `Takalaya` qui enveloppe la façade. Le POC actuel de Cortex est en Python
  (`poc/`) ; l'étape 10 le fait basculer sur takalaya avec les mêmes sorties.

`⬜` **Ouvert, en discussion (octobre 2026)** : la forme de l'intellect et la manière dont il interroge takalaya. Les pistes
discutées vont d'un modèle de langage qui émet des requêtes de parcours explicites, à des ponts plus intégrés (projection d'états
internes vers des notions). Rien n'est décidé ; aucune spec ne s'en déduit encore.

---

# 6. Le catalogue des cas : ce que takalaya doit stocker, et comment

Le catalogue d'origine (septembre 2026) listait les phrases que le stockage devait représenter sans perte. Les exemples sont en
anglais, la langue du corpus. Voici comment chaque famille de cas est traitée aujourd'hui.

| Cas | Phrase | Représentation | Étape |
|---|---|---|---|
| A1–A2 transitif, passif | *The cat eats the mouse* / *is eaten by* | `eat{agent: cat, patient: mouse}` ; l'ordre des mots ne compte pas | 2 `✅` |
| A3 ditransitif | *He gave her a book* | `give{agent: he, patient: book, bénéficiaire: her}` | 2 `✅` |
| A4–A5 définition, attribut | *ML is a field of CS* ; *the sky is blue* | rôle `is_a` / `attribut` | 2 `✅` |
| A6 circonstances | *built the dam in the valley in 1930* | une partie par circonstance (`lieu`, `temps`…) | 2 `✅` |
| B1, B5 groupe nominal | *The United States Army built the dam* | `army{attribut: united_states}` comme partie ; la projection nourrit aussi army | 2 `✅` |
| B2–B4 épithète, adverbe, génitif | *the blue mouse*, *quickly*, *the capital of France* | parties du groupe ou de l'événement ; `detours` les sépare des participants | 2–3 `✅` |
| C1–C6 portée | *do not*, *No dog can fly*, *can*, *all/some*, *was*, *is warming* | parties `polarité`, `modalité`, `quant`, `temps`, `aspect` | 4 `⬜` |
| C7–C8 comparatif, superlatif | *faster than*, *the highest* | rôles `supérieur`/`inférieur`/`axe`, `compare` | 4–5 `⬜` |
| C9 condition | *If it rains, the match is cancelled* | un composé dont la condition est une partie | 3–4 |
| D1–D5 récursion | *believe that…*, *said that…*, *I think that she knows that he lied* | une partie est un composé, sans limite de profondeur | 3 `✅` |
| E1–E2 coordination | *Cats and dogs eat fish* | deux parties de même rôle (les doublons restent dans le squelette) | 2 `✅` |
| E3 portée ambiguë | *old men and women* | `⬜` non résolu | — |
| E4 liaison | *then*, *while*, *because* | rôles entre composés | 3 |
| F1–F2 apposition, anaphore dans la phrase | *Paris, the capital of France* | résolu par Cortex avant l'écriture | Cortex |
| F3 anaphore entre phrases | *Robert enters. He sits down.* | `⬜` hors de takalaya ; demande un modèle dédié | — |
| F4 polysémie | *computer memory* / *human memory* | une étiquette, deux notions ; Cortex choisit par `candidates` | 2 `✅` |
| F5 synonymie | *car* / *automobile* | alias calculé la nuit | 8 `⬜` |
| G1–G2 langues | *pomme de terre* / *potato* | deux étiquettes, une notion | 7 `⬜` |
| H traits de surface | *cat/cats*, *ate/eats* | colonne `traits` par langue ; formes fléchies | 4, 7 `⬜` |
| I ambiguïtés d'attachement | *saw the man with the telescope* | `⬜` tranché par l'analyseur de Cortex | — |

---

# 7. Où trouver quoi

| Document | Contenu |
|---|---|
| `docs/SPEC-ARCHITECTURE.md` (dépôt Cortex) | la spec de référence de Cortex entier ; §5.10 la frontière avec takalaya, §5.11 les calques |
| `docs/FONCTIONNEL.md` (dépôt Cortex) | la machine décrite sans le langage : ce qu'elle fait, ce qu'elle permet, ce qu'elle rate |
| `takalaya/REALISATION-FINALE.md` | la forme finale de takalaya, la référence (D42–D58) |
| `takalaya/MODELE.md` | la forme des objets, en résumé, avec l'exemple de bout en bout |
| `takalaya/SPECS-A-CADRER.md` | chaque décision, numérotée, avec son contexte et son état |
| `takalaya/roadmap/00-index.md` → `10-…` | la marche à suivre, brique par brique, avec chaque fonction en bloc à copier |
| `takalaya/roadmap/short-updates/` | ce qu'une décision tardive change dans le code déjà écrit |
| `takalaya/code/tests/` | les contrats : un fichier par étape, plus les aides `common/` qui jouent le rôle de Cortex |
| `takalaya/cours/reference/` | l'implémentation de référence, en `.rs.txt`, et les cours |

Les décisions les plus structurantes :

| Décision | Ce qu'elle fixe |
|---|---|
| D38 | le poids est un compte entier ; le PMI est un cache recalculé |
| D39–D40 | la mémoire courte est un calque sur une base gelée |
| D42–D47 | le composé hash-consé, la projection, la subsomption |
| D48, D55 | les étiquettes par langue ; deux tables, la langue des textes fixée à la création |
| D51–D52 | une arête, deux tables, des tranches ; la disposition physique du nœud |
| D54 | `memory/` ne connaît aucun sens : familles et rôles sont des numéros |
| D56 | l'API : résoudre, puis écrire et lire par ids, le rôle toujours explicite |
| D57 | la famille statistique est déclarée dans le `Layout` ; le miroir ne porte que le compte |
| D58 | les numéros de famille appartiennent à la base, choisis à sa création |

---

# 8. Pourquoi aucune bibliothèque existante ne convient

| Structure | Ce qu'elle donne | Ce qu'elle rate |
|---|---|---|
| Graphe de propriétés (Neo4j) | liens typés, propriétés d'arête | la réification est manuelle ; aucune proximité |
| RDF + RDF-star | typage, réification native | purement symbolique : ni proximité ni comptes |
| Hypergraphe (HypergraphDB) | l'événement à plusieurs rôles | outils immatures ; pas de proximité |
| AMR | la représentation complète d'une phrase | c'est le modèle d'une phrase, pas d'une mémoire : ni poids, ni échelle |
| Plongements de graphes (TransE) | vecteurs, proximité | vecteurs denses illisibles : contraire à la thèse |

takalaya tient les deux à la fois. Le profil d'une notion est une liste de liens comptés vers d'autres notions : on peut le lire
comme un graphe (`army →agent→ build : 3`) et le comparer comme un vecteur, puisque chaque autre notion est une dimension nommée
(la proximité de §4.1 se calcule directement sur ce format). Le composé hash-consé apporte la réification (l'idée vient de
RDF-star) et l'événement à rôles (l'idée vient de la sémantique néo-davidsonienne), et la portée est faite de parties de ce
composé.

---

# 9. Points ouverts

| Question | Où elle se pose |
|---|---|
| La forme de l'intellect de Cortex, et comment il interroge takalaya | §5 ; discussion d'octobre 2026, rien de décidé |
| Fermer l'inventaire des rôles (aujourd'hui `role("agnet")` crée un rôle à partir d'une faute de frappe) | D56 point 6 |
| Les points d'observation réservés aux tests (`allocated`, `memory()`) sont publics | API, à trancher |
| La portée de coordination ambiguë (*old men and women*) | catalogue E3 |
| La coréférence entre phrases | catalogue F3, hors de takalaya |
| Les ambiguïtés d'attachement : les garder ou forcer une lecture | catalogue I |

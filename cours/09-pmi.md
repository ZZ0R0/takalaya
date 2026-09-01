# Cours 9 — Le PMI : la mesure de poids du projet, des maths au Rust

> D'où vient le poids dérivé d'un lien. Ce cours construit la formule symbole par
> symbole depuis TES structures (`Edge.count`, `Node.occurrences`, `Memory.z_alpha`),
> la calcule à la main sur un graphe de quatre arêtes, puis donne l'outillage Rust
> pour que tu l'écrives toi-même. Décisions : D38 (compte stocké, PMI en lecture),
> D38.5 (cache `Edge.pmi` par sommeil), et le choix **monde A / monde B** sur la
> marge — A décidé, B en réserve (étape 2+).

---

## 1. La question à laquelle le PMI répond

Le compte brut ne mesure pas l'affinité. `guitare` co-occurre souvent avec `de` —
parce que `de` co-occurre avec **tout**. La bonne question est :

> **« Voir ces deux notions ensemble est-il plus fréquent que ce que le hasard
> prédirait, connaissant la banalité de chacune ? »**

PMI = *Pointwise Mutual Information* (Church & Hanks, 1990). Sa forme d'école :

```
PMI(a, b) = ln [ P(a,b) / (P(a) · P(b)) ]
```

- `P(a,b)` — la fréquence observée de la paire ;
- `P(a) · P(b)` — la fréquence que la paire **aurait si `a` et `b` étaient
  indépendants** (définition même de l'indépendance : les probabilités se
  multiplient) ;
- le `ln` cale l'échelle : rapport = 1 (pur hasard) → **0** ; plus fréquent que le
  hasard → positif ; moins → négatif.

---

## 2. Les trois propriétés du logarithme qu'on va utiliser

Tout le passage « formule d'école → formule de production » repose sur trois
identités, rien d'autre :

```
ln(x · y)  =  ln x + ln y          le produit devient une somme
ln(x / y)  =  ln x − ln y          la division devient une soustraction
ln(x^α)    =  α · ln x             l'exposant sort devant
```

---

## 3. Les symboles, un par un, avec leur provenance

**Nos liens sont dirigés** (D11) : entre `a` et `b` il peut exister **deux** arêtes,
`a→b` et `b→a`, avec deux comptes indépendants — deux observations différentes
(l'ingestion décide qui est source ; à l'étape 2, les rôles). Tout ce qui suit se
calcule **par arête**, jamais par paire.

L'exemple de travail du cours — quatre arêtes, avec les deux sens `guitare`↔`corde`
différents :

```
guitare→corde 12      corde→guitare 3      guitare→musique 2      piano→musique 8
```

| Symbole | Nom | Provenance dans le code | Valeurs sur l'exemple |
|---|---|---|---|
| `c(a→b)` | le compte de l'arête | `Edge.count` — le nombre de fois où l'ingestion a vu cette observation dirigée | `c(g→c)=12`, `c(c→g)=3`, `c(g→m)=2`, `c(p→m)=8` |
| `m(x)` | la marge du nœud | `Node.occurrences` — voir §6 (monde A) et §7 (monde B) | §6 |
| `Z_α` | la somme des marges lissées | `Memory.z_alpha` (`f64`) | §6 |
| `D` | le total des paires du corpus | **nulle part** — il s'annule dans la dérivation (§5) | 12+3+2+8 = 25 |

---

## 4. Pourquoi la forme d'école échoue en production

**Défaut 1 — l'explosion des paires rares.** Deux mots de marge 5 chacun, vus
ensemble **1 fois** par coïncidence, dans un corpus de `D = 10⁸` paires :

```
rapport = (1/10⁸) / (2,5·10⁻⁸ × 2,5·10⁻⁸) ≈ 1,6·10⁷      →  PMI ≈ 16,6
```

Une coïncidence unique entre deux raretés bat toutes les vraies affinités massives
du graphe. Il faut amortir les marges faibles.

**Défaut 2 — le négatif est du bruit.** « Vus ensemble moins que le hasard » est,
pour l'écrasante majorité des paires, indistinguable de « corpus trop petit pour
les avoir croisées ». Et un lien du graphe mesure une affinité — un score négatif
n'a aucun consommateur. On tronque à 0 (la variante s'appelle **PPMI**, *Positive*
PMI).

**Les corrections de production** sont celles de Levy & Goldberg (2015) — ce que
word2vec fait implicitement, ce que `poc/cortex/comptage.py::calculer_poids` fait
explicitement, et notre référence d'exactitude (le test T10.7 comparera à 10⁻⁴ près).

**La correction du défaut 1 : le lissage α = 0,75, côté cible seulement.** On
remplace la fréquence de la cible par une version **aplatie** : `m(b)^0,75 / Z_α`.
L'exposant < 1 remonte les marges faibles en proportion. Démonstration chiffrée —
trois contextes de marges 10 000, 100 et 16 :

```
fréquence brute du rare :   16 / 10 116                    = 0,0016
fréquence lissée du rare :  16^0,75 / Z_α = 8 / 1 039,6    = 0,0077     ← 4,9× plus « probable »
```

Le rare étant présumé 4,9× plus fréquent, co-occurrer avec lui devient 4,9× moins
surprenant : son PMI **baisse de ln(4,9) ≈ 1,6**. L'explosion est matée.

**Effet secondaire voulu : la direction.** α n'amortit que la pénalité de la
**cible**. À comptes égaux :

```
pmi(a→b) − pmi(b→a) = (1−α) · (ln m(b) − ln m(a)) = 0,25 · (ln m(b) − ln m(a))
```

— le lien est plus fort **du rare vers le fréquent** (`corde→guitare` >
`guitare→corde` à évidence égale). C'est le poids dirigé de la SPEC 5.6.9.1.

---

## 5. La dérivation : de l'école à la forme fermée

On écrit la forme d'école avec les estimateurs (`N` = la somme de toutes les
marges) et on applique les trois propriétés du ln :

```
pmi_α(a→b) = ln P(a,b)          − ln P(a)           − ln P_α(b)
           = [ln c(a→b) − ln D] − [ln m(a) − ln N]  − [0,75·ln m(b) − ln Z_α]
```

Les totaux `D` et `N` sont **les mêmes pour toutes les arêtes** : ils s'annulent
entre eux (à une constante globale près, qui décale tous les scores d'un même
offset et ne change aucune comparaison — la convention de production, celle de
`comptage.py`, fixe le zéro via `Z_α` et laisse tomber cette constante). Il reste :

```
┌────────────────────────────────────────────────────────────────────────┐
│  pmi(a→b) = max( 0 ,  ln c(a→b) + ln Z_α − ln m(a) − 0,75 · ln m(b) )  │
└────────────────────────────────────────────────────────────────────────┘
```

| Terme | Rôle |
|---|---|
| `ln c(a→b)` | l'évidence — l'observation dirigée elle-même |
| `− ln m(a)` | la pénalité de banalité de la source, plein tarif |
| `− 0,75·ln m(b)` | la même pour la cible, amortie (anti-explosion + direction) |
| `+ ln Z_α` | la normalisation qui cale « 0 = hasard » |
| `max(0, ·)` | la troncature PPMI (défaut 2) |

---

## 6. MONDE A — la marge tous-bouts `✅ décidé (01/09)`

**Définition.** Une **seule** marge par nœud : son nombre total d'apparitions dans
des paires, **source et cible confondues** :

```
m(x) = Σ c(x→·)  +  Σ c(·→x)
```

C'est le choix de `comptage.py` (les deux `np.add.at` de `calculer_poids`), et son
sens : la pénalité de fréquence mesure la **banalité globale** d'une notion — un mot
omniprésent est un mauvais témoin d'affinité quel que soit le bout où il apparaît.
Un seul `u64` par nœud : `Node.occurrences`.

**Le calcul complet sur l'exemple.** Les marges :

```
m(guitare) = (12+2) sortant + 3 entrant  = 17
m(corde)   =  3 sortant     + 12 entrant = 15
m(musique) =  0             + (2+8)      = 10
m(piano)   =  8             + 0          =  8
```

La normalisation :

```
Z_α = 17^0,75 + 15^0,75 + 10^0,75 + 8^0,75
    = 8,372  + 7,622  + 5,623  + 4,757     = 26,374        ln Z_α = 3,272
```

Les quatre PMI du graphe :

```
pmi(guitare→corde)   = ln 12 + 3,272 − ln 17 − 0,75·ln 15
                     = 2,485 + 3,272 − 2,833 − 2,031   =  0,893

pmi(corde→guitare)   = ln 3  + 3,272 − ln 15 − 0,75·ln 17
                     = 1,099 + 3,272 − 2,708 − 2,125   = −0,462  → 0   (troncature)

pmi(guitare→musique) = ln 2  + 3,272 − ln 17 − 0,75·ln 10
                     = 0,693 + 3,272 − 2,833 − 1,727   = −0,595  → 0   (troncature)

pmi(piano→musique)   = ln 8  + 3,272 − ln 8  − 0,75·ln 10
                     = 2,079 + 3,272 − 2,079 − 1,727   =  1,545
```

**Les trois leçons, lisibles dans ces quatre nombres :**

1. **La direction porte d'abord par l'évidence** : `g→c` (12 observations) donne
   0,893 ; `c→g` (3 observations) tombe sous le hasard → 0. Deux arêtes, deux
   comptes, deux résultats.
2. **La fréquence est pénalisée** : `guitare→musique` a plus d'évidence brute (2)
   que de surprise — deux notions banales ensemble, le hasard suffit → 0.
3. **L'exclusivité gagne** : `piano→musique` décroche le meilleur score (1,545)
   avec 8 observations seulement — parce que `piano` n'apparaît **jamais ailleurs**.
   C'est exactement ce que le PMI doit récompenser.

**L'entretien (D38.5).** À chaque `set(a, b, count)` — `ancien` étant le compte
remplacé (0 si l'arête est neuve) :

```
m(a) += count ; m(a) −= ancien          (dans cet ordre : m contient déjà `ancien`,
m(b) += count ; m(b) −= ancien           aucun passage sous zéro possible)
z_alpha += m_nouveau^0,75 − m_ancien^0,75     pour chacun des deux nœuds
```

`occurrences` reste **exact** (arithmétique entière) ; `z_alpha` dérive d'un chouïa
(flottant) — la passe globale du sommeil (`global_pmi_update`) recalcule tout
exactement et remet les compteurs à la vérité. Entre deux sommeils, la dérive de
tout le système est ~10⁻³ (tout passe par des ln de grandes sommes) : le cache
`Edge.pmi` de la veille reste juste, et les arêtes fraîches du jour se calculent
avec les marges vivantes.

---

## 7. MONDE B — les marges par sens `🔸 en réserve (étape 2+)`

**Définition.** Deux marges par nœud, une par position :

```
m_out(x) = Σ c(x→·)          m_in(x) = Σ c(·→x)

pmi_B(a→b) = max( 0 , ln c(a→b) + ln Z_in − ln m_out(a) − 0,75·ln m_in(b) )
             avec Z_in = Σ m_in(x)^0,75    (la normalisation suit le côté cible)
```

Le hasard de référence devient « voir `a` **en position source** et `b` **en
position cible** ». Sur l'exemple, pour `guitare→corde` : `m_out(guitare) = 14`,
`m_in(corde) = 12`, `Z_in = 12^0,75 + 3^0,75 + 10^0,75 = 14,350` →

```
pmi_B(guitare→corde) = 2,485 + 2,664 − 2,639 − 1,864 = 0,646     (contre 0,893 en A)
pmi_B(piano→musique) = 2,079 + 2,664 − 2,079 − 1,727 = 0,937     (contre 1,545 en A)
```

Pas une nuance cosmétique : une autre hypothèse de hasard, d'autres valeurs.

**Quand B devient pertinent :** à l'étape 2, les nœuds-événements sont des
carrefours **orientés** — `eat#1` est presque toujours *cible* de rôles et
*source* d'un seul `is_a`. Le monde A lisse ce déséquilibre dans une marge unique ;
le monde B le mesure. **Coût :** deux `u64` par nœud au lieu d'un, et `Z` côté
entrant. **Statut :** décision du 01/09 — A maintenant, B à réévaluer quand les
événements existeront.

---

## 8. Le Rust — imports, méthodes, pièges

**Imports : aucun.** Les maths flottantes sont des **méthodes de `f64`** dans la
bibliothèque standard — ne cherche pas de crate.

| Math | Rust | Piège |
|---|---|---|
| `ln x` | `x.ln()` sur un `f64` | `(0.0).ln()` = `−inf`, négatif → NaN : **garde avant l'appel**, jamais après |
| `x^0,75` | `x.powf(ALPHA)` | ~20–40 ns l'appel — une raison de plus pour le cache `Edge.pmi` |
| entier → flottant | `count as f64`, `m as f64` | toujours **avant** `.ln()` |
| rangement | `v as PMI` (`f32`) | au tout dernier moment seulement |
| troncature | `v.max(0.0)` ou un `if` | — |

**Pourquoi `f64` en interne et `f32` au rangement :** `ln(Z_α)` porte sur une somme
qui atteindra 10⁹ ; le `f32` n'a que ~7 chiffres significatifs, ses arrondis
mangeraient la dérive qu'on cherche justement à contrôler. On calcule tout en
`f64`, on stocke le résultat final en `f32` (4 octets par arête, D38.5).

**Les signatures** (les corps sont à toi — tout le §6 s'y traduit ligne à ligne) :

```rust
const ALPHA: f64 = 0.75;

/// La formule du cadre (§5), avec ses gardes (count == 0 ou m == 0 → 0.0).
fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI;

/// Le sommeil : (1) recompter les marges exactes en parcourant toutes les arêtes
/// (les DEUX bouts, monde A) et calculer Z_α ; (2) remplir chaque Edge.pmi via
/// pmi_value ; (3) écrire marges et Z_α exacts dans les structures.
pub fn global_pmi_update(&mut self);

/// L'arête fraîche du jour : lire m(source), m(target), z_alpha — PUIS prendre le
/// get_mut et écrire edge.pmi. (L'emprunteur impose l'ordre : lectures d'abord,
/// &mut ensuite.)
pub fn update_pmi(&mut self, source: NodeId, target: NodeId) -> Result<(), MemoryError>;
```

---

## 9. Les nombres de validation

Ton implémentation est juste si, sur le graphe de quatre arêtes du §3, elle sort
(à 10⁻³ près) :

```
pmi(guitare→corde)   = 0,893        pmi(corde→guitare)   = 0
pmi(piano→musique)   = 1,545        pmi(guitare→musique) = 0
```

et si, après n'importe quelle suite de `set`, `global_pmi_update` ne change
**aucune** valeur de `Node.occurrences` (l'entretien entier est exact — seul
`z_alpha` bouge d'un chouïa). Le test officiel de l'étape 10 (T10.7) comparera en
plus à `comptage.py::calculer_poids` sur les mêmes comptes.

---

## 10. Ce qu'il faut retenir

- Le PMI mesure **la surprise d'une co-occurrence** connaissant la banalité de
  chacun — 0 = hasard, tronqué en dessous (PPMI).
- La production ajoute le **lissage α = 0,75 côté cible** : il mate l'explosion des
  paires rares **et** crée la direction (plus fort du rare vers le fréquent).
- Le calcul se fait **par arête dirigée** : `c(a→b)` et `c(b→a)` sont deux
  évidences distinctes.
- **Monde A (décidé)** : une marge par nœud, tous bouts confondus. **Monde B
  (réserve, étape 2+)** : une marge par sens, pour les carrefours orientés.
- Trois cases : `c` dans `Edge.count`, `m` dans `Node.occurrences`, `Z_α` dans
  `Memory.z_alpha` ; le résultat en cache dans `Edge.pmi`, recalculé par sommeil.
- Rust : zéro import — `x.ln()`, `x.powf(0.75)` ; gardes avant les `ln` ; `f64`
  dedans, `f32` au rangement.

---

## Références

- **Church & Hanks, 1990** — *Word Association Norms, Mutual Information, and
  Lexicography* : l'origine du PMI en linguistique.
- **Levy & Goldberg, 2014-2015** — *Neural Word Embedding as Implicit Matrix
  Factorization* puis *Improving Distributional Similarity…* : le lien
  word2vec ↔ PMI, et le lissage α = 0,75.
- **Baroni & Lenci, 2010** — *Distributional Memory* : la même pondération sur des
  triplets typés (notre étape 2).
- `poc/cortex/comptage.py::calculer_poids` — l'implémentation de référence du
  projet (T10.7).
- SPEC-ARCHITECTURE **5.6.9.1** (poids dirigé), SPECS-A-CADRER **D38/D38.5**.

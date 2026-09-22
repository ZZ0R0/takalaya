# Cours 10 — `z_alpha` entretenu par différence, et les micro-écarts

## Le problème

La formule du PMI (cours 09) a un terme global, `z_alpha` : la somme, sur **tous** les
nœuds, de leur marge élevée à la puissance α (0,75). Une marge, c'est la somme des comptes
de profil d'un nœud, sortants et entrants (D53). Exemple à quatre nœuds :

```
nœud     marge   marge^0,75
army      10       5,62
build     40      15,91
dam        3       2,28
attack     1       1,00
                  ───────
z_alpha =         24,81
```

Chaque PMI a besoin de `z_alpha`. Le recalculer à chaque écriture ou à chaque `update_pmi`
coûte un parcours de tous les nœuds : 10⁵ lectures pour mettre à jour une arête, 10⁸ à
l'échelle du cahier des charges. C'est ce que faisait `update_pmi` depuis l'étape 1, et ce
que tu as refusé.

## La résolution : entretenir, pas recalculer

`z_alpha` est un champ de `Memory`. Quand une écriture de profil change la marge d'un nœud
de `m_old` à `m_new`, la somme change exactement de `m_new^α − m_old^α`. On n'a donc pas
besoin des autres nœuds : on ajoute la différence. Une écriture touche deux nœuds (la
source et la cible), donc deux différences, deux `powf`.

Déroulé : `accumulate(army, agent, build, 1)`. La marge de army passe de 10 à 11 ; celle
de build de 40 à 41.

```
z_alpha  =  24,81
         + (11^0,75 − 10^0,75)  =  + (6,04 − 5,62)  =  + 0,428
         + (41^0,75 − 40^0,75)  =  + (16,21 − 15,91) =  + 0,299
         =  25,54
```

Le recalcul complet donnerait 6,04 + 16,21 + 2,28 + 1,00 = 25,54. Même valeur, sans avoir
touché dam ni attack.

Un `set` qui **baisse** un compte marche pareil : `m_new < m_old`, la différence est
négative, `z_alpha` diminue. C'est pour ça que les deux anciennes marges sont lues avant
l'écriture, dans `accumulate` comme dans `set`.

Coût : deux `powf` par écriture de profil, environ 40 ns chacun. Mesuré sur l'ingestion de
référence : aucun ralentissement visible (100 000 événements en 180 ms).

## Les micro-écarts, et comment ils sont gérés

`z_alpha` est un `f64`, un flottant à 53 bits de mantisse. Chaque addition d'une petite
différence à une grande somme perd un peu de précision : à `z_alpha ≈ 10⁷` (une base de
10⁸ événements), le dernier bit vaut environ 2 × 10⁻⁹, et chaque `+=` peut être faux
d'à peu près la moitié de ça. Après un milliard d'écritures, l'écart accumulé peut
atteindre quelque chose comme 10⁻⁹ × √10⁹ ≈ 3 × 10⁻⁵ en valeur absolue, soit 3 × 10⁻¹² en
relatif. Sur un PMI, qui prend le logarithme de `z_alpha`, c'est invisible : `ln(z(1 +
3·10⁻¹²)) − ln(z) = 3·10⁻¹²`. Un PMI est un `f32`, précis à 10⁻⁷.

Mais l'écart ne se corrige pas tout seul, et on ne veut pas dépendre d'un raisonnement sur
les bornes. Deux mécanismes le remettent à zéro :

1. **`global_pmi_update`** (le « sommeil », chaque nuit) recalcule `z_alpha` en entier — elle
   parcourt de toute façon toutes les arêtes pour poser leur PMI, la somme des marges est
   moins chère que ça — et **pose la valeur exacte dans le champ**. L'écart accumulé depuis
   la nuit précédente disparaît.
2. **`recompute_margins`** (après une consolidation ou une fusion d'alias, étape 8) finit par
   la même resynchronisation, parce que les marges viennent de changer en bloc.

Et une vérification, pas un mécanisme : `z_alpha_recount()` recalcule la valeur exacte à la
demande ; le test T10.8 écrit 200 liens et deux remplacements dont un à zéro, puis exige
`|z_alpha − z_alpha_recount| < 10⁻⁶`. Si un jour l'entretien se désynchronise (une écriture
de profil qui ne passerait pas par `accumulate`/`set`), c'est ce test qui le dira.

## Ce que ça change dans le plan

L'étape 10 prévoyait cet entretien derrière un drapeau `live_pmi`. Il est maintenant fait
dès l'étape 2, toujours : `update_pmi` lit le champ, et l'étape 10 n'a plus qu'à poser
`Edge.pmi` à chaque écriture quand le drapeau est levé. Le monde « entretenu seulement si
`live_pmi` » a été écarté : il laissait `update_pmi` avec un parcours complet ou une valeur
périmée.

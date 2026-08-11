# Cours 5 — Modèles de triplets et réification

> Comment le monde stocke des relations typées `(source, rôle, cible)`, comment on
> les interroge dans tous les sens, et comment on fait une assertion *sur* une
> assertion — ta réification. C'est le cours qui relie ta structure aux modèles
> établis du savoir.

---

## 1. Le triplet, unité universelle du savoir

Presque toutes les représentations formelles du savoir se ramènent au **triplet**
`(sujet, prédicat, objet)` :

```
(paris, capitale_de, france)
(chat,  mange,        souris)
```

C'est le modèle de **RDF** (Resource Description Framework), le standard du web
sémantique depuis 2004. Tes `(source, rôle, cible)` **sont** des triplets RDF, où
le rôle est le prédicat. Tu es dans une lignée établie, avec trente ans d'outils
derrière.

Deux mondes voisins à connaître :
- **RDF / triplestore** — tout est triplet, requêtes en SPARQL. Rigoureux,
  interopérable, mais lourd et symbolique pur.
- **Property graph** (Neo4j) — nœuds et arêtes portent des propriétés. Plus souple,
  moins standard. Requêtes en Cypher.

Ta structure est un hybride : triplets (comme RDF) mais pondérés et vectoriels
(ce que ni RDF ni Neo4j ne font nativement).

---

## 2. Indexer les triplets pour requêter dans tous les sens

Un triplet `(paris, capitale_de, france)` doit répondre à des questions qui fixent
n'importe lesquels de ses trois termes :

- « de quoi Paris est-elle la capitale ? » → sujet + prédicat fixés
- « quelle est la capitale de la France ? » → prédicat + objet fixés
- « quelles capitales connaît-on ? » → prédicat fixé
- « qu'est-ce qui relie Paris et la France ? » → sujet + objet fixés

**Un seul index ne peut pas répondre vite à tout ça.** La solution des
triplestores : **indexer le même triplet plusieurs fois, dans des ordres
différents.**

```
SPO :  sujet    → prédicat → objet     (les liens sortants de X)
POS :  prédicat → objet    → sujet     (qui a telle relation vers Y)
OSP :  objet    → sujet    → prédicat  (qui pointe vers Y, et comment)
```

Chaque ordre est trié pour qu'une question qui fixe son préfixe se résolve par
recherche directe. Trois index = les six combinaisons couvertes.

> **Pour takalaya :** tu n'as pas besoin des six ordres. Le cours 2 § 6 le
> disait — deux ou trois suffisent (par source, par cible, éventuellement par
> rôle). Mais le **principe** est le même que RDF : la question détermine l'index,
> et les index se construisent à l'ingestion. Étudie comment un triplestore
> (Apache Jena, ou le moteur RDF de Oxigraph en Rust) organise ça.

---

## 3. Le problème de la réification : parler d'un triplet

Voici le cœur du cours, et ta famille D.

Le triplet plat ne peut pas exprimer « les scientifiques croient que la terre se
réchauffe ». Pourquoi ? Parce que l'objet de `croire` n'est pas une chose, c'est
**une assertion entière** : `(terre, se_réchauffe)`.

```
voulu :   (scientifiques, croient, ⟨terre se_réchauffe⟩)
                                     ^^^^^^^^^^^^^^^^^^^^
                                     un triplet comme objet
```

Un triplet dont un terme est lui-même un triplet — c'est la **récursion**, et le
triplet plat ne l'a pas. Il faut la **réification** : donner un **nom** à
l'assertion pour pouvoir en parler.

---

## 4. Les trois façons de réifier

Le monde a inventé trois solutions. Il faut les connaître pour choisir la tienne.

### 4.1 — La réification classique RDF (verbeuse)

On crée un nœud qui *représente* l'assertion, et on décrit ses parties :

```
_assertion1  est_un        Énoncé
_assertion1  a_pour_sujet  terre
_assertion1  a_pour_verbe  se_réchauffer
scientifiques  croient     _assertion1
```

- ✅ Marche en RDF standard, sans extension.
- ❌ Quatre triplets pour un seul fait. Lourd, lent, difficile à lire.

### 4.2 — RDF-star (moderne, recommandé comme modèle)

L'extension **RDF-star** (RDF 1.2, en cours de standardisation) permet
d'**imbriquer** un triplet directement comme sujet ou objet d'un autre :

```
scientifiques  croient  << terre se_réchauffe >>
```

Le `<< ... >>` est un triplet imbriqué, adressable, sans les quatre lignes de 4.1.
C'est exactement ce que ta réification demande, et c'est **le modèle à étudier de
près** — la communauté a passé des années à le concevoir, autant s'en inspirer.

### 4.3 — Le nœud-événement (sémantique néo-davidsonienne)

L'approche linguistique, mentionnée dans tes specs (D3). Au lieu de réifier après
coup, **chaque verbe crée dès le départ un nœud-événement** auquel les rôles se
rattachent :

```
e1  est_un      événement_de_réchauffement
e1  agent       terre
scientifiques  croient  e1     ← croire pointe vers l'événement, naturellement
```

- ✅ La réification devient gratuite : tout événement est déjà un nœud nommé, donc
  déjà l'objet possible d'un autre verbe. Pas de cas spécial.
- ✅ Résout **aussi** le problème du cours précédent (D3) : les rôles d'un même
  événement restent groupés autour de `e1`, au lieu de se mélanger sur le verbe
  partagé.
- ❌ Un nœud par occurrence d'événement → beaucoup de nœuds, et il faut décider
  lesquels fusionner à l'agrégation.

**C'est l'option la plus cohérente pour takalaya**, parce qu'elle unifie deux de
tes décisions ouvertes (D1 réification et D3 événement) en une seule : *le verbe
est un nœud-événement, et un nœud-événement est réifiable par nature.*

---

## 5. La tension avec l'agrégation — le point délicat

Tes specs distinguent le **chemin** (une phrase, précise) et le **graphe**
(l'agrégat, statistique). La réification vit facilement dans le chemin. Dans le
graphe agrégé, elle pose une vraie question :

> « les scientifiques croient que la terre se réchauffe » (un événement précis)
> vs « on croit beaucoup de choses sur beaucoup de sujets » (l'agrégat)

Quand on agrège mille phrases avec des croyances, faut-il :
- **garder chaque assertion réifiée** distincte ? → le graphe explose, mais reste
  précis ;
- **agréger les assertions similaires** ? → il faut définir « similaire » entre
  deux sous-assertions, ce qui est difficile ;
- **ne réifier que dans le chemin**, et n'agréger au graphe que le fait « croire
  est fréquemment lié à des propositions sur le climat » ? → perte de précision,
  mais graphe gérable.

`⬜` C'est la vraie décision de D1, et elle se pose **au niveau de l'agrégation**,
pas de l'extraction. Note-la précisément : *la réification est-elle une propriété
du chemin seul, ou remonte-t-elle dans le graphe permanent, et sous quelle forme
agrégée ?*

---

## 6. Recommandation de parcours d'étude

1. Comprends **RDF** et les triplets (le modèle de base) — n'importe quelle intro
   RDF.
2. Comprends **l'indexation multi-ordre** (SPO/POS/OSP) — c'est ta § 2.
3. Étudie **RDF-star** — c'est ta réification, déjà conçue par d'autres.
4. Étudie la **sémantique néo-davidsonienne** — c'est l'angle linguistique qui
   unifie réification et événement.
5. Regarde **Oxigraph** (Rust) — un triplestore en Rust, pour voir comment tout ça
   se code dans ton langage.

---

## 7. Ce qu'il faut retenir

- Tes `(source, rôle, cible)` sont des triplets RDF pondérés. Lignée établie.
- Requêter dans tous les sens = indexer dans plusieurs ordres, à l'ingestion.
- La réification (assertion sur assertion) a trois solutions ; **le nœud-événement
  est la plus cohérente pour toi** car il unifie D1 et D3.
- La vraie difficulté n'est pas d'extraire la réification, c'est de décider **si et
  comment elle remonte dans le graphe agrégé**.

---

## 8. Exercice de compréhension

1. Pourquoi un seul index de triplets ne suffit-il pas, et combien d'ordres faut-il
   pour couvrir toutes les questions ?
2. Pourquoi le triplet plat ne peut-il pas exprimer « X croit que Y fait Z » ?
3. En quoi le nœud-événement rend-il la réification « gratuite » ?
4. Pourquoi la réification est-elle facile dans le chemin et difficile dans le
   graphe agrégé ?

---

## Références

- **RDF** — la primer du W3C (« RDF 1.1 Primer »)
- **RDF-star** — la spécification « RDF-star and SPARQL-star » (W3C, en cours)
- **Oxigraph** (Rust) — `github.com/oxigraph/oxigraph`, un triplestore en Rust
- **Sémantique néo-davidsonienne** — Davidson, « The Logical Form of Action
  Sentences » (1967) ; Parsons, *Events in the Semantics of English* (1990)
- **Apache Jena** — pour voir un triplestore mûr (Java) et son indexation

# TAKALAYA — MODÈLE : la forme du nœud, du lien, du chemin

> Le document qui **fige la forme des objets**, pour ne plus jamais se reposer la
> question « duet, triplet ou quadruplet ? ». Prévu par la roadmap (étape 0).
> Voir aussi : `SPECS-GLOBALES.md` §2 (les objets), `../SPEC-ARCHITECTURE.md` 2.4.

`✅` décidé · `🔸` proposé · `⬜` ouvert

---

## 1. L'invariant : on stocke toujours des arêtes groupées par source

- Un **nœud** = une notion (une idée), désignée par un **entier** — jamais par son texte (D8).
- Une **arête** = un lien dirigé d'un nœud **source** vers un nœud **cible**, portant un **poids**.

`✅` **Le stockage est TOUJOURS le même : les arêtes groupées par leur source.**

```
math = [ (science, …), (calcul, …), … ]     ← toutes les arêtes qui partent de math
```

`math[(science, 2.0), …]` n'est **pas** une forme différente de `(math, science, 2.0)` :
c'est **la même arête**, rangée sous sa source. Deux façons de la voir :

- `(math, science, 2.0)` = **une arête écrite à plat** — la forme d'**entrée** (ingestion, discussion) ;
- `math = [(science, 2.0), …]` = **la forme stockée** — sur le disque (adjacence, puis CSR).

---

## 2. Ce qui varie : ce qu'il y a DANS une arête — et ça s'enrichit par étape

### 2.1 — Duet `(source, cible, poids)` — étape 1 `✅`

Association nue, **pas de rôle**.

```
à plat  :  (math, science, 2.0)
stocké  :  math = [ (science, 2.0) ]
```

Sens : « math et science vont ensemble, force 2.0 » — **sans dire comment**. C'est ce que
la brique **B2** accumule.

### 2.2 — Triplet typé `(source, rôle, cible, poids)` — étape 2 `🔸`

On ajoute un **rôle** = la place qu'une notion occupe (agent = qui fait, patient = qui
subit, identité = ce que c'est, lieu, attribut…).

```
à plat  :  (math, identité, science, 2.0)     « math EST une science »
stocké  :  math = [ (science, identité, 2.0) ]
```

Écrit à plat, ça fait **quatre éléments** (source, rôle, cible, poids), mais c'est « un
triplet sujet-relation-objet » + un poids. Ça marche pour une relation **binaire** (2 notions).

### 2.3 — Nœud-événement (réification) — étapes 3–4 `🔸`

Quand la relation a **plus de 2 participants**, elle ne tient pas dans un seul triplet.
Le **verbe devient un nœud**, et chaque participant s'y accroche par un rôle (D1,
sémantique néo-davidsonienne).

```
« le chat mange la souris dans la cuisine »
e = nœud-événement "manger"            (un nœud comme un autre)
chat    →agent→   e
souris  →patient→ e
cuisine →lieu→    e
```

Un nœud-événement **n'est pas une exception** : c'est un nœud de plus, rangé exactement
comme les autres.

---

## 3. Récapitulatif

| Ce que tu écris | Ce que c'est | Étape |
|---|---|---|
| `math[(science, 2.0), …]` | la **forme de stockage** (arêtes groupées par source) | toujours |
| `(math, science, 2.0)` | une arête d'**association** à plat (duet + poids) | 1 |
| `(math, identité, science, 2.0)` | une arête **typée** à plat (triplet + poids) | 2 |
| `chat→agent→e`, `souris→patient→e` | un **nœud-événement** + ses rôles (≥ 3 participants) | 3–4 |

---

## 4. La règle qui rend tout ça constructible

`✅` **Chaque étape AJOUTE, ne refond jamais :**

- étape 1 : l'arête stocke `(cible, poids)` ;
- étape 2 : + une colonne `rôle` → `(cible, rôle, poids)` ;
- réification : **rien de plus dans l'arête** — juste des **nœuds** en plus (les
  événements), rangés comme les autres.

C'est pourquoi on code l'étape 1 en **duet sans se fermer aucune porte** : le rôle et les
événements viennent par-dessus, sans toucher à ce qui existe.

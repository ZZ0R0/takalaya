# ÉTAPE 7 — Les calques d'aspect

> **Amendement du 4 septembre 2026 (D48, SPEC 2.6.6).** Le calque phonétique est le
> premier des **calques lexicaux** : un par langue (`fr`, `en`, `ja`, `rust`…), chacun un
> `Layer` (D40) qui porte les nœuds-étiquettes de cette langue et leurs arêtes (`dénote`,
> `de`, `traduit`) ; `Symbols.by_string` est indexé par `(LangId, chaîne)`. La colonne
> `aspect` de B7.1 (sens / son / quantité) reste ; « son » devient le calque `phon`.


**Objectif :** porter, en parallèle du sens, d'autres décompositions de la même entrée
— le **son** d'abord (SPEC-ARCHITECTURE 2.7, 2.8.3). Même machinerie, une colonne de
plus. (La **quantité**, autrefois prévue ici, est passée à l'étape 4, B4.5.)

**Prérequis :** étape 4 verte (même machinerie de colonne).

---

## B7.1 — La colonne `aspect`

**Ce que c'est.** Un `u8` par nœud : 0 = `sens` (défaut, non stocké), 1 = `son`. (Il n'y a
plus d'axe « hauteur » — SPEC 2.8.)

**Ce que ça change dans le code.** `Memory` : `aspect: HashMap<NodeId, u8>` ;
`set_aspect`, `aspect(id)`, `nodes_of_aspect(a)` — tout en ids (règle D33). Et un **filtre de lecture** : `links_in_aspect(source,
aspect)` — les voisins dont l'aspect est celui demandé. `🔸` Le filtre sur les liens
(et pas seulement les nœuds) se déduit de l'aspect de la cible — pas de colonne
d'arête.

**Validation — `tests/aspect.rs` :**
- **T7.1** trois nœuds `sens`, deux `son` ; `nodes_of_aspect(son)` en rend deux ; la colonne ne contient pas les `sens`.
- **T7.2** `set_aspect(x, sens)` retire l'entrée (le défaut n'est pas stocké).

**Piège.** L'aspect est une étiquette de **nœud** ; ne la duplique pas sur les arêtes.

---

## B7.2 — La décomposition phonétique

**Ce que c'est.** Des nœuds d'aspect `son` — une forme phonétique par mot (`/kæt/`) —
reliés aux notions de sens par un rôle réservé `sounds_like`, et entre eux par
l'association. **D'où vient** la forme phonétique (règles, dictionnaire, modèle
graphème→phonème) est un détail **d'ingestion Cortex** (2.7.4). takalaya stocke ce
qu'on lui donne.

`⬜` **SPECS-GLOBALES §5 #9** : calque séparé, ou fusionné aux traits de surface (B4.2) ?
**Proposition :** séparé — les traits de surface sont des **histogrammes sur une
arête de sens** ; la phonétique est un **jeu de nœuds** avec leur propre voisinage.
Deux formes différentes, deux mécanismes.

**Ce que ça change dans le code.** `Takalaya` : `pub fn phonetic(&mut self, notion: &str, form: &str)`
(interne `form`, la marque d'aspect `son` dans `Memory`, pose l'arête
`notion →sounds_like→ form`) ; `sounds_like(notion) -> Vec<&str>` (les notions dont la
forme phonétique est voisine — la proximité de l'étape 1 **restreinte à l'aspect son**,
un filtre en ids dans `Memory`).

**Validation :**
- **T7.3** `ver`, `verre`, `vert` → même forme `/vɛʁ/` → `sounds_like("ver")` = `{verre, vert}`.
- **T7.4** `closest("cat", …)` (aspect sens) **n'est pas pollué** par les nœuds `son`.

---

## Fin d'étape

- [ ] `tests/aspect.rs` vert ; commit + push.
- [ ] `SPECS-A-CADRER.md` : D30 (phonétique = calque séparé) — ou l'inverse si le code montre le contraire.

# Mise à jour D53 — la marge de profil stockée dans le nœud

> Note de migration pour le code déjà écrit au pas 2 et au pas 3 de l'étape 2. La décision
> est consignée en `SPECS-A-CADRER.md` D53 ; la roadmap 02 (§2.3, §3.1, §3.2, §3.3), 08 et 10
> sont à jour. Ce fichier ne dit que **ce qui change dans tes fichiers**, dans l'ordre où tu
> les as écrits. Une fois appliqué, il peut être supprimé.

## Ce qui change, en une phrase

La marge d'un nœud (la somme de ses comptes PROFIL sortants et entrants, le `m_source` /
`m_target` du PMI) n'est plus recalculée en parcourant ses tranches : elle est **un champ du
nœud**, entretenu par les deux seules fonctions qui écrivent dans PROFIL, `accumulate` et
`set`. `link` et `set_count` ne changent pas.

## 1. `nodes.rs` — un champ de plus

```rust
pub struct Node {
    pub(crate) out: Adj,
    pub(crate) r#in: Adj,
    pub(crate) margin: u64,     // Σ des comptes PROFIL sortants + entrants — entretenu par profile.rs
}
```

Rien d'autre : `Default` le met à 0, `touch` crée un nœud à marge 0. Les tests unitaires
de `nodes.rs` ne changent pas.

## 2. `mod.rs` — rien

`link` et `set_count` restent exactement ce que la roadmap 02 §3.1 décrit : valider, deux
`entry`, les compteurs. Elles ne connaissent pas les familles, elles ne touchent pas à
`margin`. Si tu avais commencé à y mettre une lecture de marge ou un `if family ==
PROFIL`, retire-le.

Deux détails pour plus tard : `clone_all` (étape 8) doit recopier `margin` avec les arêtes ;
`z_alpha_recount` (étape 10) appelle `margin(node_id)` sans paramètre de famille.

## 3. `profile.rs` — `accumulate` et `set` entretiennent la marge

`accumulate` : appeler `link` avec PROFIL ; **si ça a réussi**, ajouter `count` à la marge
de la source et à celle de la cible. Deux `get_mut` sur `self.nodes`, l'un après l'autre :

```rust
pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    self.link(source_node_id, PROFIL, role_node_id, target_node_id, count)?;
    self.nodes.get_mut(source_node_id).unwrap().margin += count as u64;
    self.nodes.get_mut(target_node_id).unwrap().margin += count as u64;
    Ok(())
}
```

Les `unwrap` sont sûrs : `link` a déjà refusé si un des nœuds n'existait pas.

`set` : un `replace` peut baisser ; la marge bouge de la **différence** entre le nouveau
compte et l'ancien. L'ancien compte se lit par `weight` avant d'écrire (0 si l'arête
n'existe pas) :

```rust
pub fn set(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    let previous_count = self.weight(source_node_id, role_node_id, target_node_id).unwrap_or(0);
    self.set_count(source_node_id, PROFIL, role_node_id, target_node_id, count)?;
    for node_id in [source_node_id, target_node_id] {
        let node = self.nodes.get_mut(node_id).unwrap();
        node.margin = node.margin + count as u64 - previous_count as u64;   // l'addition AVANT la soustraction : jamais négatif
    }
    Ok(())
}
```

Déroulé : l'arête (army, agent, build) vaut 3, la marge de army vaut 10. `set` à 5 : la
marge passe à 10 + 5 − 3 = 12. `set` à 0 : 12 + 0 − 5 = 7.

L'étape 10 ajoutera trois lignes à chacune (lire les deux marges avant, `refresh_live_pmi`
après) ; pas maintenant.

## 4. `pmi.rs` — `margin` devient une lecture, plus de paramètre `family`

```rust
pub(crate) fn margin(&self, node_id: NodeId) -> u64 {
    self.nodes.get(node_id).map(|node| node.margin).unwrap_or(0)
}
```

Et une fonction de plus, pour l'étape 8 (à écrire dès maintenant, elle tient en six
lignes, ou à l'étape 8 : ton choix) :

```rust
/// Recalculer toutes les marges depuis les arêtes — après un rejeu brut (consolidation, fusion des alias).
pub(crate) fn recompute_margins(&mut self) {
    let node_ids: Vec<NodeId> = self.nodes.ids().collect();
    for node_id in node_ids {
        let node = self.nodes.get(node_id).unwrap();
        let margin = node.out.family(PROFIL).map(|(_, edge)| edge.count as u64).sum::<u64>()
            + node.r#in.family(PROFIL).map(|(_, edge)| edge.count as u64).sum::<u64>();
        self.nodes.get_mut(node_id).unwrap().margin = margin;
    }
}
```

Dans `update_pmi` et `global_pmi_update`, chaque `self.margin(x, PROFIL)` devient
`self.margin(x)`. Le reste de ces deux fonctions ne change pas : `update_pmi` garde son
`z_alpha_recount` (le parcours de tous les nœuds — c'est lui qui coûte, pas les marges,
et c'est l'étape 10 qui l'entretient par différence).

## 5. Ce que ça ne change pas

- `compound.rs` : la projection (`project`) écrit dans PROFIL en appelant `accumulate`, pas
  `link` — c'est déjà ce que dit le pas 6. Si tu avais écrit `self.link(…, PROFIL, …)` dans
  `project`, remplace par `self.accumulate(…)`, sinon la marge ne suit pas la projection.
- `nature.rs`, `adj.rs`, `reserved.rs`, `symbols.rs`, `ids.rs`, `lib.rs` : rien.
- Les tests : aucun ne change. `cargo test --lib` et `--test takalaya` doivent donner le
  même résultat avant et après.

## Vérifier

Après migration, sur la base de l'exemple de la roadmap (`accumulate(35, 31, 34, 1)`,
`accumulate(35, 32, 34, 2)` sur une base où 31 à 35 existent) : `margin(35) == 3`,
`margin(34) == 3`, `margin(31) == 0` (un rôle n'a pas de marge de profil : il n'est ni
source ni cible). Puis `set(35, 31, 34, 5)` : `margin(35) == 7`. Tu peux le poser en test
unitaire dans `memory/tests.rs`.

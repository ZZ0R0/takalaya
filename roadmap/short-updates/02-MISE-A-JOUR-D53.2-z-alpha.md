# Mise à jour D53.2 — `z_alpha` entretenu par différence (avant d'attaquer §3.3, `pmi.rs`)

> À faire **après** la mise à jour D53 (la marge stockée) et **avant** le §3.3 de la roadmap
> 02. Ce document ne contient que les modifications préalables, dans les fichiers déjà
> écrits : `mod.rs` et `profile.rs`. Ce que `pmi.rs` en fera est décrit au §3.3, que tu
> reprends ensuite. La décision : `SPECS-A-CADRER.md` D53.2 ; le pourquoi et les micro-écarts :
> `cours/10-z-alpha-entretenu.md`.

## Ce qui change, en une phrase

`z_alpha`, la somme sur tous les nœuds de leur marge élevée à la puissance α (le terme
global de la formule du PMI), devient un champ de `Memory`, mis à jour à chaque écriture de
profil par la **différence** que cette écriture provoque, au lieu d'être recalculé en
parcourant toute la base.

## 1. `mod.rs` — un champ dans `Memory`

```rust
pub struct Memory {
    …                        // ce que tu as déjà : nodes, skeletons, collisions, total_count, update_count
    z_alpha: f64,            // Σ marge^α sur tous les nœuds — entretenu par accumulate/set, resynchronisé par global_pmi_update
}
```

`#[derive(Default)]` le met à 0.0 : juste pour une base vide (aucune marge, somme nulle).
`link` et `set_count` ne changent pas.

Vérifie que `ALPHA` est importé en tête de `mod.rs` (`use crate::{ALPHA, Count, NodeId, PMI};`) :
`profile.rs` en a besoin par `use super::*;`.

## 2. `profile.rs` — une ligne dans `accumulate`, une dans `set`, une fonction privée

Les deux anciennes marges se lisent **avant** l'écriture ; l'appel à `update_z_alpha` se fait
**après** la mise à jour des marges. Ce que tu as déjà, avec les lignes ajoutées marquées `// +` :

```rust
pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    let (m_source_old, m_target_old) = (self.margin(source_node_id), self.margin(target_node_id));   // +
    self.link(source_node_id, PROFIL, role_node_id, target_node_id, count)?;
    self.nodes.get_mut(source_node_id).unwrap().margin += count as u64;
    self.nodes.get_mut(target_node_id).unwrap().margin += count as u64;
    self.update_z_alpha(source_node_id, target_node_id, m_source_old, m_target_old);                 // +
    Ok(())
}

pub fn set(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    let previous_count = self.weight(source_node_id, role_node_id, target_node_id).unwrap_or(0);
    let (m_source_old, m_target_old) = (self.margin(source_node_id), self.margin(target_node_id));   // +
    self.set_count(source_node_id, PROFIL, role_node_id, target_node_id, count)?;
    for node_id in [source_node_id, target_node_id] {
        let node = self.nodes.get_mut(node_id).unwrap();
        node.margin = node.margin + count as u64 - previous_count as u64;
    }
    self.update_z_alpha(source_node_id, target_node_id, m_source_old, m_target_old);                 // +
    Ok(())
}

/// z_alpha ajusté PAR DIFFÉRENCE : + (nouvelle marge^α − ancienne marge^α), pour chacun des deux nœuds.
fn update_z_alpha(&mut self, source_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    let (m_source, m_target) = (self.margin(source_node_id), self.margin(target_node_id));
    self.z_alpha += (m_source as f64).powf(ALPHA) - (m_source_old as f64).powf(ALPHA)
                  + (m_target as f64).powf(ALPHA) - (m_target_old as f64).powf(ALPHA);
}
```

`margin(node_id)` est la lecture de champ de D53 (dans `pmi.rs`) : si tu ne l'as pas encore
écrite, écris-la maintenant, elle tient en une ligne :
`self.nodes.get(node_id).map(|node| node.margin).unwrap_or(0)`.

Déroulé : la marge de army passe de 10 à 11, celle de build de 40 à 41 : `z_alpha` gagne
(11^0,75 − 10^0,75) + (41^0,75 − 40^0,75) = 0,428 + 0,299. Un `set` qui baisse un compte
donne une différence négative : `z_alpha` diminue. C'est pour ça que les anciennes marges
sont lues avant d'écrire.

## 3. Ce que le §3.3 (`pmi.rs`) attendra de ces deux fichiers

Rien de plus. Quand tu reprends le §3.3 : `update_pmi` lit `self.z_alpha` au lieu de
recalculer ; `global_pmi_update` recalcule la somme complète **et la pose dans le champ**
(`self.z_alpha = z_alpha;`) — c'est la resynchronisation qui efface les micro-écarts
flottants ; `recompute_margins` finit par la même ligne ; et deux lecteurs publics,
`z_alpha()` (le champ) et `z_alpha_recount()` (la somme exacte, pour vérifier). Tout ça est
écrit au §3.3.

## Vérifier

Sur une base où les nœuds 31 à 35 existent : `accumulate(35, 31, 34, 1)`, puis
`accumulate(35, 32, 34, 2)`, puis `set(35, 31, 34, 5)`. À chaque étape, une fois le §3.3
fait : `(memory.z_alpha() - memory.z_alpha_recount()).abs() < 1e-9`. En attendant, le
champ vaut, après les trois appels : 7^0,75 + 7^0,75 (les nœuds 35 et 34, marge 7 chacun) =
8,65 ; les rôles 31 et 32 ont une marge nulle et ne comptent pas.

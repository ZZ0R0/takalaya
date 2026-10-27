//! L'export (étape 9) : un sous-graphe et une trace en JSON pour un outil externe (Gephi, d3) ; la Snapshot plate, triée,
//! DÉTERMINISTE, pour le diff d'une nuit à l'autre et l'archivage (`save` reste le fichier de travail). Le JSON est écrit à la
//! main par `format!`, sans dépendance ; l'export parle en NOMS : un composé est rendu par `render(id)`.
use crate::memory::Families;
use crate::reserved::{EST, NOTION, RESERVED_COUNT};
use crate::walk::Frontier;
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::Path;

/// Un sous-graphe exporté : les nœuds avec leur rendu, les arêtes avec le nom de leur rôle.
pub struct Subgraph {
    pub nodes: Vec<(NodeId, String)>,
    pub edges: Vec<(NodeId, String, NodeId, Count)>,
}

/// json_string — À quoi ça sert : une chaîne JSON valide, sans dépendance (pas de `serde`).
/// Exemple : `json_string("dit \"oui\"")` rend `"dit \"oui\""`, guillemets compris ; `json_string("a\nb")` rend `"a\nb"` avec la
/// barre oblique écrite.
/// Ce qu'elle fait : remplace, dans cet ordre, la barre oblique inverse par deux, le guillemet par `\"`, le saut de ligne par `\n` ;
/// puis met le tout entre guillemets.
fn json_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

impl Takalaya {
    /// neighborhood — À quoi ça sert : « ce qu'il y a autour de cette notion », à `hops` sauts, pour un visualiseur (Gephi, d3).
    /// Exemple : `neighborhood(n42, 2, 500)` rend au plus 500 nœuds, et chaque arête relie deux nœuds présents ;
    /// `neighborhood(n42, 0, 500)` rend un nœud et aucune arête ; un id qui n'existe pas rend un sous-graphe vide.
    /// Ce qu'elle fait : un parcours en largeur, depuis un id (D56 : l'appelant a résolu le nom).
    ///   1. si `self.memory.exists(start_node_id)` est faux, rend un sous-graphe vide ;
    ///   2. un ensemble `visited`, une frontière `[départ]`, et le départ dans la liste des nœuds avec son `render` ;
    ///   3. `hops` fois : pour chaque nœud de la frontière, pour chaque (rôle, cible, compte) de `links_typed` dans la famille
    ///      comptée : si la cible n'est pas visitée et que la liste n'a pas atteint `max_nodes`, la prendre (dans `visited`, dans la
    ///      liste avec son rendu, dans la frontière suivante) ; si la cible est visitée (maintenant ou avant), ajouter l'arête
    ///      (source, `render(rôle)`, cible, compte) ;
    ///   4. dès que la liste atteint `max_nodes`, s'arrêter, au milieu d'un nœud s'il le faut : sans cet arrêt strict, un hub ferait
    ///      exploser l'export ; rend `Subgraph { nodes, edges }`.
    pub fn neighborhood(&self, start_node_id: NodeId, hops: usize, max_nodes: usize) -> Subgraph {
        let mut nodes: Vec<(NodeId, String)> = Vec::new();
        let mut edges: Vec<(NodeId, String, NodeId, Count)> = Vec::new();
        if !self.memory.exists(start_node_id) {
            return Subgraph { nodes, edges };
        }
        let stats_family = self.families().stats;
        let mut visited: FxHashSet<NodeId> = FxHashSet::default();
        let mut frontier = vec![start_node_id];
        visited.insert(start_node_id);
        nodes.push((start_node_id, self.render(start_node_id)));
        for _ in 0..hops {
            let mut next_frontier = Vec::new();
            for &node_id in &frontier {
                for (role_node_id, target_node_id, count) in self.memory.links_typed(node_id, stats_family) {
                    if !visited.contains(&target_node_id) {
                        if nodes.len() >= max_nodes {
                            break;
                        }
                        visited.insert(target_node_id);
                        nodes.push((target_node_id, self.render(target_node_id)));
                        next_frontier.push(target_node_id);
                    }
                    if visited.contains(&target_node_id) {
                        edges.push((node_id, self.render(role_node_id), target_node_id, count));
                    }
                }
            }
            frontier = next_frontier;
            if nodes.len() >= max_nodes {
                break;
            }
        }
        Subgraph { nodes, edges }
    }

    /// to_json — À quoi ça sert : le sous-graphe en JSON, écrit à la main par `format!`.
    /// Exemple : un nœud et une arête rendent `{"nodes":[{"id":42,"name":"n42"}],"edges":[{"source":42,"role":"assoc","target":7,"count":1}]}`.
    /// Ce qu'elle fait : une chaîne `{"id":…,"name":…}` par nœud (le nom par `json_string`), une chaîne
    /// `{"source":…,"role":…,"target":…,"count":…}` par arête ; les deux listes jointes par des virgules dans `{"nodes":[…],"edges":[…]}`.
    pub fn to_json(&self, subgraph: &Subgraph) -> String {
        let node_entries: Vec<String> = subgraph
            .nodes
            .iter()
            .map(|(node_id, name)| format!("{{\"id\":{node_id},\"name\":{}}}", json_string(name)))
            .collect();
        let edge_entries: Vec<String> = subgraph
            .edges
            .iter()
            .map(|(source_node_id, role_name, target_node_id, count)| {
                format!("{{\"source\":{source_node_id},\"role\":{},\"target\":{target_node_id},\"count\":{count}}}", json_string(role_name))
            })
            .collect();
        format!("{{\"nodes\":[{}],\"edges\":[{}]}}", node_entries.join(","), edge_entries.join(","))
    }

    /// trace_to_json — À quoi ça sert : sortir un raisonnement (le chemin, ses rôles, son motif, son score), pas un sous-graphe.
    /// Exemple : `trace_to_json(&frontier, hunt)` rend `{"steps":[{"order":1,"id":…,"name":"lynx"},{"order":2,…,"name":"cat"},
    /// {"order":3,…,"name":"hunt"}],"edges":[{"from":…,"role":"≈","to":…},{"from":…,"role":"agent","to":…}],"motif":["≈","agent"],
    /// "score":2.18…}` : 2,18 = `series(3.42, 6)`.
    /// Ce qu'elle fait : 1. prend `walk::trace_roles`, `walk::trace`, et le partiel de ce nœud dans `frontier.partials`, s'il y en a
    /// un ; 2. `steps` : un objet par nœud de la trace, avec son ordre (à partir de 1), son id et son rendu ; 3. `edges` : un objet par
    /// pas, avec le départ, le rendu du rôle et l'arrivée ; 4. `motif` : les rôles du partiel, rendus ; 5. le `score` du partiel, 0
    /// s'il n'y en a pas ; rend l'objet JSON.
    pub fn trace_to_json(&self, frontier: &Frontier, node_id: NodeId) -> String {
        let steps = crate::walk::trace_roles(&self.memory, frontier, node_id);
        let path = crate::walk::trace(frontier, node_id);
        let partial = frontier.partials.iter().find(|partial| partial.node == node_id);
        let step_entries: Vec<String> = path
            .iter()
            .enumerate()
            .map(|(index, &step_node_id)| format!("{{\"order\":{},\"id\":{step_node_id},\"name\":{}}}", index + 1, json_string(&self.render(step_node_id))))
            .collect();
        let edge_entries: Vec<String> = steps
            .iter()
            .map(|&(from_node_id, role_node_id, to_node_id)| {
                format!("{{\"from\":{from_node_id},\"role\":{},\"to\":{to_node_id}}}", json_string(&self.render(role_node_id)))
            })
            .collect();
        let motif_entries: Vec<String> = partial
            .map(|partial| partial.motif.iter().map(|&role_node_id| json_string(&self.render(role_node_id))).collect())
            .unwrap_or_default();
        let score = partial.map(|partial| partial.score).unwrap_or(0.0);
        format!(
            "{{\"steps\":[{}],\"edges\":[{}],\"motif\":[{}],\"score\":{score}}}",
            step_entries.join(","),
            edge_entries.join(","),
            motif_entries.join(",")
        )
    }
}

/// Une étiquette exportée : (langue, chaîne, ce qu'elle dénote : (id, compte)…).
pub type SnapshotLabel = (u16, String, Vec<(u32, u32)>);

/// La Snapshot : la base à plat et triée, sans rien de dérivé (ni `pmi`, ni `confidence`, ni miroirs, ni ids d'allocation) :
/// deux bases de même contenu donnent les mêmes octets, même produites par deux processus.
#[derive(Archive, Serialize, Deserialize)]
pub struct Snapshot {
    /// Les noms des langues, dans l'ordre (« vocabulaire » d'abord) : `langs[lang_index]`.
    pub langs: Vec<String>,
    /// La langue des textes (D55) : l'import reconstruit la base avec elle.
    pub text_lang: String,
    /// Les familles de la base (D58) : l'import la reconstruit rangée pareil.
    pub families: Families,
    /// Les étiquettes de chaque langue, triées par (langue, chaîne).
    pub labels: Vec<SnapshotLabel>,
    /// (composé, tête, compte) — par composé croissant.
    pub heads: Vec<(u32, u32, u32)>,
    /// (composé, rôle, partie) — triées.
    pub parts: Vec<(u32, u32, u32)>,
    /// (famille, source, rôle, cible, compte) — toutes sauf la structure, familles libres comprises, triées.
    pub edges: Vec<(u8, u32, u32, u32, u32)>,
    /// (notion-nombre, valeur) — par id.
    pub numbers: Vec<(u32, f64)>,
    /// Étape 11 (D65) : les dénotations de portée, (langue, chaîne, calque, nœud) — triées.
    pub scoped: Vec<(u16, String, u32, u32)>,
}

impl Takalaya {
    /// snapshot — À quoi ça sert : la base à plat et triée, sans rien de dérivé : deux bases de même contenu donnent les mêmes octets,
    /// même produites par deux processus (le `HashMap` de `by_string` a un ordre aléatoire par processus ; ici tout est trié). C'est
    /// ce qu'on `diff` d'une nuit à l'autre.
    /// Exemple : deux appels sur la même base rendent des Snapshots égales ; T9.4 compare les octets avec un fichier écrit par un
    /// autre processus.
    /// Ce qu'elle fait :
    ///   1. les étiquettes : pour chaque langue (avec son index) et chaque étiquette, un triplet (index, chaîne copiée, `denotes`
    ///      copié) ; la liste triée ;
    ///   2. pour chaque nœud et chaque arête de sa table sortante : famille `families.structure` et rôle `kind` → un triplet dans
    ///      `heads` (composé, tête, compte) ; autre arête de `families.structure` → un triplet dans `parts` (composé, rôle, partie) ;
    ///      toute autre arête (comptée, nature, dérivée, ou d'une famille libre) → un quintuplet dans `edges` ; les tables entrantes
    ///      ne sont jamais lues (ce sont des miroirs) ; les trois listes triées ;
    ///   3. `numbers` : chaque nœud qui a une valeur numérique, avec elle, trié par id ;
    ///   4. `scoped` (étape 11) : chaque dénotation de portée en (langue, chaîne, calque, nœud), homonymes compris (D76), triées ;
    ///   5. `langs`, `text_lang`, `families` ; rend la `Snapshot`.
    pub fn snapshot(&self) -> Snapshot {
        let mut labels: Vec<SnapshotLabel> = Vec::new();
        for (lang_index, language) in self.symbols.langs.iter().enumerate() {
            for label in &language.labels {
                labels.push((lang_index as u16, label.text.to_string(), label.denotes.clone()));
            }
        }
        labels.sort();
        let layout = self.memory.layout();
        let families = layout.families;
        let mut heads = Vec::new();
        let mut parts = Vec::new();
        let mut edges = Vec::new();
        for node_id in self.memory.ids() {
            for (key, edge) in self.memory.out(node_id).unwrap().iter() {
                if key.family() == families.structure {
                    if key.role() == layout.kind {
                        heads.push((node_id, key.node, edge.count));
                    } else {
                        parts.push((node_id, key.role(), key.node));
                    }
                } else {
                    edges.push((key.family(), node_id, key.role(), key.node, edge.count));
                }
            }
        }
        heads.sort_unstable();
        parts.sort_unstable();
        edges.sort_unstable();
        let mut numbers: Vec<(u32, f64)> =
            self.memory.ids().into_iter().filter_map(|node_id| self.memory.numeric(node_id).map(|value| (node_id, value))).collect();
        numbers.sort_by_key(|&(node_id, _)| node_id);
        let mut scoped: Vec<(u16, String, u32, u32)> = self
            .symbols
            .scoped_by_label
            .iter()
            .flat_map(|(&(lang_id, label_id), entries)| {
                entries.iter().map(move |&(calque_node_id, node_id)| (lang_id, label_id, calque_node_id, node_id))
            })
            .map(|(lang_id, label_id, calque_node_id, node_id)| {
                (lang_id, self.symbols.label_text(lang_id, label_id).to_string(), calque_node_id, node_id)
            })
            .collect();
        scoped.sort();
        Snapshot {
            langs: self.symbols.langs.iter().map(|language| language.name.clone()).collect(),
            text_lang: self.text_lang().to_string(),
            families,
            labels,
            heads,
            parts,
            edges,
            numbers,
            scoped,
        }
    }

    /// export_snapshot — À quoi ça sert : écrire la Snapshot dans un fichier.
    /// Exemple : `export_snapshot(&chemin)` puis `import_snapshot(&chemin)` reconstruit la base (T9.5).
    /// Ce qu'elle fait : sérialise `self.snapshot()` par `rkyv::to_bytes` (erreur → `Corrupt`) et écrit les octets par
    /// `std::fs::write` (erreur → `Io`).
    pub fn export_snapshot(&self, path: &Path) -> Result<(), TakalayaError> {
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&self.snapshot()).map_err(|error| TakalayaError::Corrupt(error.to_string()))?;
        std::fs::write(path, &bytes).map_err(|error| TakalayaError::Io(error.to_string()))
    }

    /// import_snapshot — À quoi ça sert : reconstruire une base par l'API depuis une Snapshot : les ids sont recréés (pas conservés),
    /// toutes les vérifications des couches rejouent.
    /// Exemple : `import_snapshot(export_snapshot(base))` répond comme `base` (`weight_all`, `weight`, compte des composés,
    /// `mean_quantity`, `notion_count`, `families`) avec d'autres ids.
    /// Ce qu'elle fait : lit le fichier et désérialise une `Snapshot` (dans un tampon aligné, comme `load`). Part de
    /// `Takalaya::new(&snapshot.text_lang, snapshot.families)` et d'une table `id_map` d'ancien id vers nouvel id, où les 55 réservés
    /// sont associés à eux-mêmes. Puis rejoue, dans cet ordre :
    ///   1. les étiquettes, dans l'ordre trié. Pour chaque étiquette et chaque notion qu'elle désigne : si l'ancien id a déjà un
    ///      nouvel id (une notion vue sous une autre étiquette), on ne crée rien : l'étiquette existe dans cette langue → `denote`
    ///      avec le nouvel id et le compte ; sinon `bind`. Si l'ancien id est nouveau : si la chaîne existe déjà dans cette langue, le
    ///      nouvel id est celui qu'elle désigne ; sinon le tampon crée une notion (un id neuf, `touch`, `bind`, `declare` notion) ;
    ///      l'association est inscrite dans `id_map` ;
    ///   2. (étape 11) les nœuds sans nom dans la base qui ne sont pas des composés (un calque nommé dans son parent) : un id neuf
    ///      chacun, par ancien id croissant ;
    ///   3. les valeurs numériques, recopiées sur les nouveaux ids ;
    ///   4. les composés, par ancien id croissant (les parties ont été créées avant leurs contenants) : les parties prises dans
    ///      `parts`, traduites ; `compound` avec la tête traduite et le compte ; le nouvel id inscrit dans `id_map` ;
    ///   5. (étape 11) les dénotations de portée, par `Symbols::denote_scoped` ;
    ///   6. les autres arêtes, traduites. Une arête (famille `nature`, rôle `est`) : `declare`, si la nature n'est pas déjà posée. Toute
    ///      autre (comptée, dérivée, libre) : on n'ajoute que la différence entre le compte de la Snapshot et le compte présent, lu
    ///      par `self.memory.weight` dans sa famille — la projection des composés a déjà écrit une partie des comptes de la famille
    ///      comptée ; rend la base.
    pub fn import_snapshot(path: &Path) -> Result<Takalaya, TakalayaError> {
        let raw_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(&raw_bytes);
        let snapshot =
            rkyv::from_bytes::<Snapshot, rkyv::rancor::Error>(&aligned_bytes).map_err(|error| TakalayaError::Corrupt(error.to_string()))?;
        let mut takalaya = Takalaya::new(&snapshot.text_lang, snapshot.families);
        let mut id_map: FxHashMap<u32, u32> = (1..=RESERVED_COUNT).map(|reserved_node_id| (reserved_node_id, reserved_node_id)).collect();
        // 1. les notions, par leurs étiquettes
        for (lang_index, text, denotes) in &snapshot.labels {
            let lang_id = takalaya.symbols.lang_id_or_create(&snapshot.langs[*lang_index as usize]);
            for &(old_node_id, count) in denotes {
                if let Some(&new_node_id) = id_map.get(&old_node_id) {
                    match takalaya.symbols.label_of(lang_id, text) {
                        Some(label_id) => takalaya.symbols.denote(lang_id, label_id, new_node_id, count),
                        None => {
                            takalaya.symbols.bind(lang_id, text, new_node_id)?;
                        }
                    }
                    continue;
                }
                let new_node_id = match takalaya.symbols.id_in(lang_id, text) {
                    Some(existing_node_id) => existing_node_id,
                    None => {
                        let new_node_id = takalaya.ids.next();
                        takalaya.memory.touch(new_node_id);
                        takalaya.symbols.bind(lang_id, text, new_node_id)?;
                        takalaya.declare(new_node_id, NOTION)?;
                        new_node_id
                    }
                };
                id_map.insert(old_node_id, new_node_id);
            }
        }
        // 2 (étape 11). les nœuds sans nom dans la base qui ne sont pas des composés (un calque nommé dans son parent, une
        //    variable nommée dans sa fonction) : un id neuf chacun, par ancien id croissant ; leurs natures viennent avec les arêtes
        let compound_old_node_ids: FxHashSet<u32> = snapshot.heads.iter().map(|&(old_compound_node_id, _, _)| old_compound_node_id).collect();
        let mut unnamed_old_node_ids: Vec<u32> = snapshot
            .scoped
            .iter()
            .flat_map(|&(_, _, old_calque_node_id, old_node_id)| [old_calque_node_id, old_node_id])
            .chain(snapshot.heads.iter().map(|&(_, old_head_node_id, _)| old_head_node_id))
            .chain(snapshot.parts.iter().flat_map(|&(_, old_role_node_id, old_part_node_id)| [old_role_node_id, old_part_node_id]))
            .chain(snapshot.edges.iter().flat_map(|&(_, old_source_node_id, old_role_node_id, old_target_node_id, _)| {
                [old_source_node_id, old_role_node_id, old_target_node_id]
            }))
            .filter(|old_node_id| !id_map.contains_key(old_node_id) && !compound_old_node_ids.contains(old_node_id))
            .collect();
        unnamed_old_node_ids.sort_unstable();
        unnamed_old_node_ids.dedup();
        for old_node_id in unnamed_old_node_ids {
            let new_node_id = takalaya.ids.next();
            takalaya.memory.touch(new_node_id);
            id_map.insert(old_node_id, new_node_id);
        }
        // 3. les valeurs numériques
        for &(old_node_id, value) in &snapshot.numbers {
            if let Some(&new_node_id) = id_map.get(&old_node_id) {
                takalaya.memory.set_numeric(new_node_id, value);
            }
        }
        // 4. les composés, par ancien id croissant (les parties avant les contenants)
        for &(old_compound_node_id, old_head_node_id, count) in &snapshot.heads {
            let part_node_ids: Vec<(u32, u32)> = snapshot
                .parts
                .iter()
                .filter(|&&(compound_node_id, _, _)| compound_node_id == old_compound_node_id)
                .map(|&(_, role_node_id, part_node_id)| (id_map[&role_node_id], id_map[&part_node_id]))
                .collect();
            let (new_compound_node_id, _) = takalaya.compound(id_map[&old_head_node_id], &part_node_ids, count)?;
            id_map.insert(old_compound_node_id, new_compound_node_id);
        }
        // 5 (étape 11). les dénotations de portée
        for (lang_index, text, old_calque_node_id, old_node_id) in &snapshot.scoped {
            let lang_id = takalaya.symbols.lang_id_or_create(&snapshot.langs[*lang_index as usize]);
            // D76 : un nom pris deux fois dans un calque (le type et le rôle `paramètre` d'un schéma) est rejoué comme homonyme
            takalaya.symbols.denote_scoped_homonym(lang_id, text, id_map[old_calque_node_id], id_map[old_node_id])?;
        }
        // 6. les autres arêtes : une nature (`est`) se déclare ; toute autre (comptée, dérivée, libre, et les faits de la famille
        //    nature d'un autre rôle : `dans`, `type`, `rang`… de l'étape 11) reçoit ce qui lui manque
        for &(family, old_source_node_id, old_role_node_id, old_target_node_id, count) in &snapshot.edges {
            let (source_node_id, role_node_id, target_node_id) = (id_map[&old_source_node_id], id_map[&old_role_node_id], id_map[&old_target_node_id]);
            if family == snapshot.families.nature && role_node_id == EST {
                if !takalaya.has_nature(source_node_id, target_node_id) {
                    takalaya.declare(source_node_id, target_node_id)?;
                }
            } else {
                let existing_count = takalaya.memory.weight(source_node_id, family, role_node_id, target_node_id).unwrap_or(0);
                if existing_count < count && family == snapshot.families.nature && crate::reserved::is_rule_role(role_node_id) {
                    // D77 : une règle peut être réflexive (`dossier →contient→ dossier`)
                    takalaya.memory.link_self_allowed(source_node_id, family, role_node_id, target_node_id, count - existing_count)?;
                } else if existing_count < count {
                    takalaya.memory.link(source_node_id, family, role_node_id, target_node_id, count - existing_count)?;
                }
            }
        }
        Ok(takalaya)
    }
}

//! Les lectures du calque de travail demandées par les agents F2 et F4 du plan de fusion (2 novembre 2026) : **D150** `node_lines` — tout ce
//! que `code_graphe.py` reconstruisait nœud par nœud (type, drapeaux, parent de structure, rôle et rang, profondeur, calque, nombre de
//! parties, degré entrant, nom, étendue, attributs) en un appel et en tableaux plats pour numpy ; **D151** l'arête « même nom / même
//! texte » (`name_keys`, `same_name_edges`, `nodes_with_name`) ; **D154** la valeur la plus fréquente à chaque place d'une forme
//! (`form_place_values`). Tout est générique sur le trait `Read` (la base, le pli d'une version, l'archive mappée) et sur `Names` (les noms
//! et les étendues, que `Read` ne porte pas).
//!
//! Le cas réel (`code-stdlib.rkyv`, le fichier `__init__.py` #9432 et sa fonction `main` #9439) : la fonction est un calque, son parent de
//! structure est le fichier par l'arête `fichier →corps#2→ main` (famille comptée) ; l'occurrence `nom` #9436 (« initialized ») est une
//! partie de l'affectation #9438 par `cible#1` (famille structure) ; son nom est la notion « initialized » (#9374), la valeur de sa partie
//! `attribut:nom`. `node_lines([9439, 9436])` rend ces deux lignes en 28 entiers, là où Python posait une douzaine de questions.
use crate::calque;
use crate::form::{form_leaves, FormIndex, Names, StableHasher};
use crate::layer::Read;
use crate::reserved::{is_reserved_role, CALQUE, DANS, EST, KIND, OCTET, RANG, TYPE};
use crate::{Count, NodeId};
use rustc_hash::FxHashMap;
use std::cmp::Reverse;

// ═══════════════════════════════════ D150 : la ligne d'un nœud ═══════════════════════════════════

/// Le nombre d'entiers d'une ligne : `LINE_FIELDS` `u32` par nœud, dans l'ordre des `F_*`.
pub const LINE_FIELDS: usize = 14;
/// L'id demandé (répété tel quel, même inconnu).
pub const F_ID: usize = 0;
/// Le type : l'entrée de schéma (`calque::type_of`), 0 si aucun.
pub const F_TYPE: usize = 1;
/// Les drapeaux `FLAG_*`.
pub const F_FLAGS: usize = 2;
/// Le parent de structure : le composé dont le nœud est une partie, ou le calque qui le contient (pour un calque) ; 0 si aucun.
pub const F_PARENT: usize = 3;
/// Le rôle GÉNÉRAL sous le parent (`argument` pour `argument#2` ; `dans` pour un calque) ; 0 si aucun.
pub const F_ROLE: usize = 4;
/// Le rang du rôle sous le parent (2 pour `argument#2`, 0 sans rang).
pub const F_RANK: usize = 5;
/// La profondeur de calque : le nombre de pas de `calque::parent` jusqu'au plus proche ancêtre du type `depth_type` (0 pour un nœud de ce
/// type), sinon jusqu'à la racine ; `FLAG_DEPTH_ANCHORED` dit lequel.
pub const F_DEPTH: usize = 6;
/// Le calque qui contient le nœud (`dans`) ; 0 si aucun.
pub const F_CALQUE: usize = 7;
/// Le nombre de parties de structure (voir `LinesQuery::structure_roles`).
pub const F_PARTS: usize = 8;
/// Le degré entrant : la longueur de la table entrante, toutes familles, sans la parcourir (un natif : des dizaines de milliers).
pub const F_IN_DEGREE: usize = 9;
/// Le nœud qui porte le nom : la valeur de la première partie d'un rôle de `name_roles` (la notion « main » pour l'occurrence `main`), sinon
/// le nœud lui-même s'il a un nom (un calque, une notion) ; 0 sans nom. Les noms se lisent ensuite par `names(ids)`, en un appel.
pub const F_NAME_NODE: usize = 10;
/// L'étendue : le fichier, l'octet de début, l'octet de fin (`FLAG_SPAN` dit si elle existe).
pub const F_SPAN_FILE: usize = 11;
pub const F_SPAN_START: usize = 12;
pub const F_SPAN_END: usize = 13;

/// Le nœud existe (une ligne à 0 sinon, l'id gardé).
pub const FLAG_EXISTS: u32 = 1;
/// Le nœud est un calque (`est→ calque`).
pub const FLAG_CALQUE: u32 = 2;
/// Le nœud est un composé (il a une tête).
pub const FLAG_COMPOUND: u32 = 4;
/// Le nœud a une étendue.
pub const FLAG_SPAN: u32 = 8;
/// La profondeur a trouvé un ancêtre du type `depth_type`.
pub const FLAG_DEPTH_ANCHORED: u32 = 16;
/// Le composé est retiré (compte 0, `version_retire`) : ses parties ne sont pas comptées.
pub const FLAG_RETIRED: u32 = 32;
/// D157 : le nœud est né dans la version lue (il existe dans le pli, pas dans la base) ; jamais levé par une lecture sans version.
pub const FLAG_NEW: u32 = 64;
/// D157 : la version lue a remplacé ce nœud par un autre (`version_replace` : il est la clé d'un remplacement).
pub const FLAG_REPLACED: u32 = 128;
/// D157 : la version lue a écrit une arête sortante de ce nœud (un lien ajouté, retiré ou remplacé : ce que Cortex appelle « écrit par la
/// version », D89 `touched`).
pub const FLAG_TOUCHED: u32 = 256;

/// Ce que le lecteur veut dans les lignes. Les rôles sont des ids de la base lue (`Archives` les traduit par le nom, D137).
#[derive(Clone, Copy, Debug, Default)]
pub struct LinesQuery<'a> {
    /// D157 : les rôles dont on veut le NOMBRE D'ARÊTES ENTRANTES par nœud (le nombre d'appelants d'une fonction = la tranche `appelle`) :
    /// une colonne par rôle dans `NodeLines::incoming`, dans l'ordre donné ; un rôle à rangs compte tous ses rangs ; familles structure et
    /// comptée ; la table n'est pas parcourue (`Read::in_slices`).
    pub incoming_roles: &'a [NodeId],
    /// Les rôles qui font une PARTIE DE STRUCTURE (rôles généraux, les rangs sont ramenés à leur général) : ce que Cortex appelle
    /// `parties_de` (les rôles du schéma sans les `attribut:` ni les renvois `référence`, `appelle`, `importe`, `hérite`). Rien = tout rôle
    /// qui n'est ni réservé ni dans `attribute_roles`.
    pub structure_roles: Option<&'a [NodeId]>,
    /// Les rôles dont la valeur est rendue dans `attributes` (`attribut:nom`, `attribut:contexte`, `attribut:sorte`…), par nœud, dans l'ordre
    /// des tables.
    pub attribute_roles: &'a [NodeId],
    /// Les rôles dont la valeur est le NOM ou le TEXTE du nœud, par priorité (`attribut:nom`, puis `attribut:texte`) : `F_NAME_NODE`.
    pub name_roles: &'a [NodeId],
    /// Le type depuis lequel la profondeur se compte (`fichier` : 0 pour le fichier, 1 pour ce qu'il range, 2 sous une fonction du fichier).
    pub depth_type: Option<NodeId>,
}

/// Le résultat : `lines` (N × `LINE_FIELDS`), `attributes` (M paires (rôle, valeur)), `offsets` (N + 1 : les attributs du nœud k sont
/// `attributes[offsets[k]..offsets[k+1]]`, en paires), `incoming` (D157 : N × K, K = le nombre de `incoming_roles` de la requête : le nombre
/// d'arêtes entrantes de chaque rôle demandé, dans l'ordre de la requête ; vide sans rôle demandé).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeLines {
    pub lines: Vec<u32>,
    pub attributes: Vec<u32>,
    pub offsets: Vec<u32>,
    pub incoming: Vec<u32>,
}

impl NodeLines {
    /// incoming_of — Exemple (D157) : avec `incoming_roles = [appelle]`, `incoming_of(0)` rend `[4]` pour une fonction appelée quatre
    /// fois. Ce qu'elle fait : la tranche de la ligne k dans `incoming` (K entiers), vide sans rôle demandé.
    pub fn incoming_of(&self, k: usize) -> &[u32] {
        let width = if self.is_empty() { 0 } else { self.incoming.len() / self.len() };
        &self.incoming[k * width..(k + 1) * width]
    }
    /// len — Ce qu'elle fait : le nombre de lignes.
    pub fn len(&self) -> usize {
        self.lines.len() / LINE_FIELDS
    }
    /// is_empty — Ce qu'elle fait : `len() == 0`.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
    /// line — Exemple : `line(0)[F_TYPE]` est le type du premier nœud. Ce qu'elle fait : la tranche de la ligne k.
    pub fn line(&self, k: usize) -> &[u32] {
        &self.lines[k * LINE_FIELDS..(k + 1) * LINE_FIELDS]
    }
    /// attributes_of — Exemple : `attributes_of(0)` rend `[(attribut:nom, main), (attribut:contexte, lecture)]`. Ce qu'elle fait : les paires
    /// entre deux offsets.
    pub fn attributes_of(&self, k: usize) -> Vec<(NodeId, NodeId)> {
        let (from, to) = (self.offsets[k] as usize * 2, self.offsets[k + 1] as usize * 2);
        self.attributes[from..to].as_chunks::<2>().0.iter().map(|pair| (pair[0], pair[1])).collect()
    }
    /// pack — À quoi ça sert : la forme pour numpy : quatre `bytes`, `uint32` petit-boutiens : `frombuffer(lines).reshape(-1, 14)`,
    /// `frombuffer(attributes).reshape(-1, 2)`, `frombuffer(offsets)`, `frombuffer(incoming).reshape(-1, K)` (D157 ; vide sans
    /// `incoming_roles`). Ce qu'elle fait : chaque entier en `to_le_bytes`.
    pub fn pack(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
        (pack_u32(&self.lines), pack_u32(&self.attributes), pack_u32(&self.offsets), pack_u32(&self.incoming))
    }
}

/// pack_u32 — Ce qu'elle fait : des `u32` en octets petit-boutiens.
pub fn pack_u32(values: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// pack_u64 — Ce qu'elle fait : des `u64` en octets petit-boutiens (les ids globaux de `Archives`).
pub fn pack_u64(values: &[u64]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 8);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// Un mémo indexé par id : un tableau pour les petits ids (les rôles et les types d'un schéma sont parmi les premiers nœuds d'une base : une
/// case lue en deux nanosecondes), une table de hachage au-delà.
struct ById<T: Copy> {
    small: Vec<Option<T>>,
    large: FxHashMap<NodeId, T>,
}

/// Les ids tenus dans le tableau : au-delà, la table de hachage.
const SMALL_IDS: usize = 1 << 16;

impl<T: Copy> ById<T> {
    fn new() -> ById<T> {
        ById { small: Vec::new(), large: FxHashMap::default() }
    }
    fn get(&self, node_id: NodeId) -> Option<T> {
        if (node_id as usize) < SMALL_IDS {
            self.small.get(node_id as usize).copied().flatten()
        } else {
            self.large.get(&node_id).copied()
        }
    }
    fn set(&mut self, node_id: NodeId, value: T) {
        if (node_id as usize) < SMALL_IDS {
            if self.small.len() <= node_id as usize {
                self.small.resize((node_id as usize + 1).max(1024), None);
            }
            self.small[node_id as usize] = Some(value);
        } else {
            self.large.insert(node_id, value);
        }
    }
}

/// Les mémos d'une requête : ce qui se relit d'un nœud à l'autre (le rôle général et le rang d'un rôle, « cette cible est-elle un type de
/// schéma ? », le type d'une tête, la profondeur d'un calque, le parent d'un calque).
struct Memo {
    general: FxHashMap<NodeId, (NodeId, u32)>,
    roles: ById<RoleInfo>,
    schema_type: ById<bool>,
    type_of: FxHashMap<NodeId, Option<NodeId>>,
    depth: FxHashMap<NodeId, (u32, bool)>,
}

/// Ce qu'une requête sait d'un rôle, calculé une fois par rôle distinct (une centaine) au lieu d'être recherché à chaque arête : son rôle
/// général et son rang ; s'il est réservé ; s'il est un attribut rendu ; sa priorité comme rôle de nom ; s'il fait une partie de structure.
#[derive(Clone, Copy)]
struct RoleInfo {
    general: NodeId,
    rank: u32,
    reserved: bool,
    attribute: bool,
    name_priority: Option<usize>,
    structural: bool,
}

impl Memo {
    fn new() -> Memo {
        Memo { general: FxHashMap::default(), roles: ById::new(), schema_type: ById::new(), type_of: FxHashMap::default(), depth: FxHashMap::default() }
    }

    /// role — Ce qu'elle fait : le `RoleInfo` d'un rôle, calculé à la première rencontre : le général et le rang (`general`), puis les
    /// appartenances aux listes de la requête (le rôle lui-même ou son général).
    fn role<R: Read + ?Sized, N: Names + ?Sized>(&mut self, reader: &R, names: &N, role_node_id: NodeId, query: &LinesQuery) -> RoleInfo {
        if let Some(info) = self.roles.get(role_node_id) {
            return info;
        }
        let (general, rank) = self.general(reader, names, role_node_id);
        let either = |roles: &[NodeId]| roles.contains(&role_node_id) || roles.contains(&general);
        let attribute = either(query.attribute_roles);
        let name_priority = query.name_roles.iter().position(|&r| r == role_node_id || r == general);
        let reserved = is_reserved_role(role_node_id);
        let structural = !reserved
            && match query.structure_roles {
                Some(roles) => either(roles),
                None => !attribute && name_priority.is_none(),
            };
        let info = RoleInfo { general, rank, reserved, attribute, name_priority, structural };
        self.roles.set(role_node_id, info);
        info
    }

    /// general — Ce qu'elle fait : le rôle général d'un rôle (`argument#2 →rang→ argument`, D66) et son rang, lu dans le nom après `#` (0 sans
    /// rang), gardés par rôle.
    fn general<R: Read + ?Sized, N: Names + ?Sized>(&mut self, reader: &R, names: &N, role_node_id: NodeId) -> (NodeId, u32) {
        *self.general.entry(role_node_id).or_insert_with(|| {
            let general = reader.first_link_of_family(role_node_id, reader.layout().families.nature, RANG).unwrap_or(role_node_id);
            let rank = if general == role_node_id {
                0
            } else {
                names.name_of(role_node_id).and_then(|name| name.rsplit_once('#')).and_then(|(_, rank)| rank.parse::<u32>().ok()).unwrap_or(0)
            };
            (general, rank)
        })
    }

    /// is_schema_type — Ce qu'elle fait : `calque::is_schema_type`, gardé par nœud (les cibles des projections D44 : une poignée de types).
    fn is_schema_type<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId) -> bool {
        if let Some(known) = self.schema_type.get(node_id) {
            return known;
        }
        let verdict = calque::is_schema_type(reader, node_id);
        self.schema_type.set(node_id, verdict);
        verdict
    }

    /// type_of — Ce qu'elle fait : `calque::type_of`, gardé par nœud.
    fn type_of<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId) -> Option<NodeId> {
        *self.type_of.entry(node_id).or_insert_with(|| calque::type_of(reader, node_id))
    }

    /// depth — Ce qu'elle fait : la profondeur d'un nœud (voir `F_DEPTH`) : remonte par `calque::parent` jusqu'à un nœud déjà jugé, à un
    /// nœud du type `depth_type`, ou à la racine ; chaque nœud de la chaîne reçoit sa réponse (D141 : deux nœuds d'un même fichier ne remontent
    /// le dossier qu'une fois) ; la garde de `calque::path` contre un cycle.
    fn depth<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId, first_parent: Option<NodeId>, depth_type: Option<NodeId>) -> (u32, bool) {
        let mut chain: Vec<NodeId> = Vec::new();
        let mut current_node_id = node_id;
        let mut parent_of_current = first_parent;
        let (mut depth, anchored) = loop {
            if let Some(&known) = self.depth.get(&current_node_id) {
                break known;
            }
            if depth_type.is_some() && self.type_of(reader, current_node_id) == depth_type {
                break (0, true);
            }
            if chain.len() >= calque::PATH_GUARD || chain.contains(&current_node_id) {
                break (0, false);
            }
            chain.push(current_node_id);
            let parent_node_id = match parent_of_current.take() {
                Some(parent_node_id) => Some(parent_node_id),
                None => calque::parent(reader, current_node_id),
            };
            match parent_node_id {
                Some(parent_node_id) => current_node_id = parent_node_id,
                None => {
                    // une racine : le nœud poussé en dernier est lui-même à la profondeur 0
                    chain.pop();
                    self.depth.insert(current_node_id, (0, false));
                    break (0, false);
                }
            }
        };
        // la chaîne, du plus profond au plus haut : le dernier poussé est juste sous le nœud jugé ; le premier est le nœud lui-même, dont la
        // profondeur est la dernière calculée (une chaîne vide : le nœud était déjà jugé, ou est du type : sa réponse telle quelle)
        for &seen_node_id in chain.iter().rev() {
            depth = depth.saturating_add(1);
            self.depth.insert(seen_node_id, (depth, anchored));
        }
        (depth, anchored)
    }
}

/// node_lines — À quoi ça sert (D150) : la ligne de chaque nœud, en un appel : ce que `code_graphe.py` (`Etat.lu`, `role_structurel`,
/// `profondeur`, `parties`) relisait par six à douze appels par nœud — 47 à 56 % du coût d'un pas de 10 à 20 ms.
/// Exemple (la fixture : `f` définie dans `a.py`, appelée trois fois) : `node_lines(&[f, appel_1, argument_1], &LinesQuery { structure_roles:
/// Some(&[fonction, argument, corps]), attribute_roles: &[attribut:nom, attribut:contexte], name_roles: &[attribut:nom], depth_type:
/// Some(fichier) })` : la ligne de `f` : type `fonction`, drapeaux exists | calque, parent `a.py` par `dans`, rang 0, profondeur 1, calque
/// `a.py`, 1 partie (`corps#1`), degré entrant 7, nom `f`, étendue (a.py, 0, 23) ; la ligne de l'appel : type `appel`, exists | compound,
/// parent 0 (un appel au premier niveau du fichier n'est la partie de rien), 2 parties (`fonction`, `argument#1`), étendue ; la ligne de
/// l'argument : type `nom`, parent l'appel par `argument` rang 1, profondeur 1, 0 partie, nom la notion « x », deux attributs.
/// Ce qu'elle fait, pour chaque nœud dans l'ordre donné : (1) `exists` (sinon une ligne à 0, l'id gardé) ; (2) UNE passe sur `edges_out` :
/// `type→` (le type direct), `est→ calque`, `kind` (la tête), `dans` (le calque), `octet` sauté, les rôles de `attribute_roles` /
/// `name_roles` (les attributs, familles structure et comptée, compte positif), les autres rôles de compte positif qui sont de structure
/// (`structure_roles`, ramenés au général) et dont la cible n'est pas un type de schéma (la projection D44 `nom →cible#1→ affectation` n'est
/// pas une partie) comptés comme parties — un composé retiré (compte 0) n'a aucune partie ; (3) le type : le direct, sinon la tête si elle est
/// un type de schéma, sinon le type de la tête ; (4) le parent : un calque → son calque et `dans` ; sinon la première tranche de `in_slices`
/// (familles structure puis comptée) dont le rôle est de structure, sa première source vivante (un composé retiré est sauté) ; le rôle rendu
/// est le général, le rang lu dans le nom du rôle ; (5) la profondeur (mémo) ; (6) `in_degree` ; (7) le nœud du nom ; (8) l'étendue.
pub fn node_lines<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_ids: &[NodeId], query: &LinesQuery) -> NodeLines {
    let layout = reader.layout();
    let (structure, stats, nature) = (layout.families.structure, layout.families.stats, layout.families.nature);
    let mut memo = Memo::new();
    let mut out = NodeLines {
        lines: Vec::with_capacity(node_ids.len() * LINE_FIELDS),
        attributes: Vec::new(),
        offsets: Vec::with_capacity(node_ids.len() + 1),
        incoming: Vec::with_capacity(node_ids.len() * query.incoming_roles.len()),
    };
    out.offsets.push(0);
    let mut name_candidates: Vec<(usize, NodeId)> = Vec::new();
    for &node_id in node_ids {
        let mut line = [0u32; LINE_FIELDS];
        line[F_ID] = node_id;
        if !reader.exists(node_id) {
            out.lines.extend_from_slice(&line);
            out.offsets.push((out.attributes.len() / 2) as u32);
            out.incoming.extend(std::iter::repeat_n(0u32, query.incoming_roles.len()));
            continue;
        }
        let mut flags = FLAG_EXISTS;
        let (mut type_direct, mut head, mut calque_node_id): (Option<NodeId>, Option<NodeId>, Option<NodeId>) = (None, None, None);
        let mut is_calque = false;
        let mut parts: u32 = 0;
        name_candidates.clear();
        let edges = reader.edges_out(node_id);
        // un composé retiré (compte 0, `version_retire`) n'a plus de partie
        let live = match edges.iter().find(|&&(family, role_node_id, _, _)| family == structure && role_node_id == KIND) {
            Some(_) => reader.compound_count(node_id).unwrap_or(0) > 0,
            None => true,
        };
        for &(family, role_node_id, target_node_id, count) in &edges {
            if family == nature {
                if role_node_id == TYPE && type_direct.is_none() {
                    type_direct = Some(target_node_id);
                } else if role_node_id == EST && target_node_id == CALQUE {
                    is_calque = true;
                } else if role_node_id == DANS && calque_node_id.is_none() {
                    calque_node_id = Some(target_node_id);
                }
                continue;
            }
            if family == structure {
                if role_node_id == KIND {
                    head = Some(target_node_id);
                    continue;
                }
                if role_node_id == DANS {
                    calque_node_id = Some(target_node_id);
                    continue;
                }
                if role_node_id == OCTET || !live {
                    continue;
                }
            } else if family != stats || count == 0 {
                continue;
            }
            let info = memo.role(reader, names, role_node_id, query);
            if info.reserved {
                continue;
            }
            if family == stats && memo.is_schema_type(reader, target_node_id) {
                continue; // la projection D44 (`x →attribut:nom→ nom`, `f →fonction→ appel`) : ni un attribut, ni une partie
            }
            if info.attribute {
                out.attributes.push(role_node_id);
                out.attributes.push(target_node_id);
            }
            if let Some(priority) = info.name_priority {
                name_candidates.push((priority, target_node_id));
            }
            if info.attribute || info.name_priority.is_some() || !info.structural {
                continue;
            }
            if family == structure && memo.is_schema_type(reader, target_node_id) {
                continue; // la cible d'une règle (`règle{cible: fonction}`) n'est pas une partie de structure
            }
            parts += 1;
        }
        if is_calque {
            flags |= FLAG_CALQUE;
        }
        if head.is_some() {
            flags |= FLAG_COMPOUND;
            if !live {
                flags |= FLAG_RETIRED;
            }
        }
        // le type : le direct, sinon la tête si elle est un type de schéma, sinon le type de la tête
        let type_node_id = type_direct.or_else(|| head.and_then(|head_node_id| if memo.is_schema_type(reader, head_node_id) { Some(head_node_id) } else { memo.type_of(reader, head_node_id) }));
        memo.type_of.entry(node_id).or_insert(type_node_id);
        line[F_TYPE] = type_node_id.unwrap_or(0);
        // les tranches entrantes (famille, rôle, taille), lues une fois : le parent de structure d'une partie et les colonnes `incoming` (D157)
        let slices = if !is_calque || !query.incoming_roles.is_empty() { reader.in_slices(node_id) } else { Vec::new() };
        if !query.incoming_roles.is_empty() {
            let mut counts = vec![0u32; query.incoming_roles.len()];
            for &(family, role_node_id, size) in &slices {
                if family != structure && family != stats {
                    continue;
                }
                let (general, _) = memo.general(reader, names, role_node_id);
                for (column, &wanted_role_node_id) in query.incoming_roles.iter().enumerate() {
                    if wanted_role_node_id == role_node_id || wanted_role_node_id == general {
                        counts[column] = counts[column].saturating_add(size.min(u32::MAX as usize) as u32);
                    }
                }
            }
            out.incoming.extend_from_slice(&counts);
        }
        // le parent de structure : un calque → son calque par `dans` ; sinon la première tranche entrante dont le rôle est de structure
        if is_calque {
            if let Some(parent_node_id) = calque_node_id.or_else(|| calque::parent(reader, node_id)) {
                line[F_PARENT] = parent_node_id;
                line[F_ROLE] = DANS;
            }
        } else {
            for &(family, role_node_id, _) in &slices {
                if family != structure && family != stats {
                    continue;
                }
                let info = memo.role(reader, names, role_node_id, query);
                if info.reserved || !info.structural {
                    continue;
                }
                let alive = |source: NodeId| source != node_id && reader.compound_count(source).is_none_or(|count| count > 0);
                let source_node_id = match reader.first_source_of_family(node_id, family, role_node_id) {
                    Some(first) if alive(first) => Some(first),
                    Some(_) if family == structure => reader.sources_of_family(node_id, family, role_node_id).into_iter().find(|&source| alive(source)),
                    _ => None,
                };
                if let Some(source_node_id) = source_node_id {
                    line[F_PARENT] = source_node_id;
                    line[F_ROLE] = info.general;
                    line[F_RANK] = info.rank;
                    break;
                }
            }
        }
        // la profondeur
        let (depth, anchored) = memo.depth(reader, node_id, calque_node_id, query.depth_type);
        line[F_DEPTH] = depth.min(u16::MAX as u32);
        if anchored {
            flags |= FLAG_DEPTH_ANCHORED;
        }
        line[F_CALQUE] = calque_node_id.unwrap_or(0);
        line[F_PARTS] = parts;
        line[F_IN_DEGREE] = reader.in_degree(node_id).min(u32::MAX as usize) as u32;
        // le nœud du nom : la valeur du rôle de nom le plus prioritaire, sinon le nœud lui-même s'il a un nom
        name_candidates.sort_unstable();
        line[F_NAME_NODE] = match name_candidates.first() {
            Some(&(_, value_node_id)) => value_node_id,
            None if names.name_of(node_id).is_some() => node_id,
            None => 0,
        };
        // l'étendue
        if let Some((file_node_id, start, end)) = names.span_of(node_id) {
            flags |= FLAG_SPAN;
            line[F_SPAN_FILE] = file_node_id;
            line[F_SPAN_START] = start;
            line[F_SPAN_END] = end;
        }
        line[F_FLAGS] = flags;
        out.lines.extend_from_slice(&line);
        out.offsets.push((out.attributes.len() / 2) as u32);
    }
    out
}

// ═══════════════════════════════════ D151 : l'arête « même nom / même texte » ═══════════════════════════════════

/// La clé d'un nœud sans nom.
pub const NO_NAME_KEY: u64 = 0;

/// text_key — Ce qu'elle fait : l'empreinte stable d'un texte (`StableHasher`), bit 63 à 0 ; la même sur toute base (D60 : les ids
/// diffèrent, pas les textes).
pub fn text_key(text: &str) -> u64 {
    let mut hasher = StableHasher::new();
    hasher.str(text);
    (hasher.finish() & (u64::MAX >> 1)).max(1)
}

/// name_key — À quoi ça sert (D151) : la clé qui dit « ces deux nœuds portent le même nom ou le même texte » : la valeur de la première partie
/// d'un rôle de `name_roles` (par priorité : `attribut:nom`, puis `attribut:texte`), sinon le nom du nœud lui-même (un calque, une notion) ;
/// la clé est l'empreinte du TEXTE de cette valeur, donc la même pour le calque `main`, la notion « main » et chaque occurrence `main`, et la
/// même d'une base à l'autre ; une valeur sans nom (un nombre sans étiquette) a pour clé son id avec le bit 63 levé (propre à la base).
/// Exemple : `name_key(f_def) == name_key(occurrence « f ») == name_key(notion f)` ; `name_key(appel)` vaut `NO_NAME_KEY` (un appel n'a ni
/// nom ni texte). Ce qu'elle fait : une passe sur `edges_out` (familles structure et comptée, compte positif) pour la valeur ; `text_key` du
/// nom.
pub fn name_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_id: NodeId, name_roles: &[NodeId]) -> u64 {
    let (carrier, from_role) = name_carrier(reader, node_id, name_roles);
    match names.name_of(carrier) {
        Some(text) => text_key(text),
        None if from_role => (1u64 << 63) | carrier as u64,
        None => NO_NAME_KEY,
    }
}

/// name_carrier — Ce qu'elle fait (D151, D169) : le nœud qui porte le nom d'un nœud : la valeur de la première partie d'un rôle de
/// `name_roles` (par priorité), sinon le nœud lui-même ; le booléen dit si la valeur vient d'un rôle. La règle de `name_key`, partagée avec la
/// clé souple (`tutors::loose_name_key`).
pub(crate) fn name_carrier<R: Read + ?Sized>(reader: &R, node_id: NodeId, name_roles: &[NodeId]) -> (NodeId, bool) {
    let layout = reader.layout();
    let (structure, stats, nature) = (layout.families.structure, layout.families.stats, layout.families.nature);
    let mut best: Option<(usize, NodeId)> = None;
    if !name_roles.is_empty() {
        for (family, role_node_id, target_node_id, count) in reader.edges_out(node_id) {
            if (family != structure && family != stats) || count == 0 {
                continue;
            }
            if family == stats && calque::is_schema_type(reader, target_node_id) {
                continue; // la projection D44 d'une notion vers le type de l'occurrence qui la porte
            }
            let general = reader.first_link_of_family(role_node_id, nature, RANG).unwrap_or(role_node_id);
            if let Some(priority) = name_roles.iter().position(|&r| r == role_node_id || r == general)
                && best.is_none_or(|(best_priority, _)| priority < best_priority)
            {
                best = Some((priority, target_node_id));
            }
        }
    }
    match best {
        Some((_, value_node_id)) => (value_node_id, true),
        None => (node_id, false),
    }
}

/// name_keys — Ce qu'elle fait (D151) : `name_key` pour chaque nœud, dans l'ordre.
pub fn name_keys<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_ids: &[NodeId], name_roles: &[NodeId]) -> Vec<u64> {
    node_ids.iter().map(|&node_id| name_key(reader, names, node_id, name_roles)).collect()
}

/// same_name_edges — À quoi ça sert (D151) : l'arête « même nom / même texte » du calque de travail : pour chaque nœud de A, les nœuds de B qui
/// portent le même nom ou le même texte (F2 : la valeur « version » du but appariée aux nœuds du fichier qui portent ce nom ; F4 : les
/// candidats de copie ancrés sur les feuilles connues).
/// Exemple : `same_name_edges(&[f_def], &[appel_1, argument_1, x_read], &[attribut:nom])` rend `[]` (l'appel n'a pas de nom, les arguments
/// s'appellent `x`) ; `same_name_edges(&[argument_1], &[x_read, argument_2], …)` rend `[(argument_1, x_read), (argument_1, argument_2)]`.
/// Ce qu'elle fait : les clés de B rangées par clé (l'ordre de B gardé), puis pour chaque a de A dans l'ordre, les b de même clé non nulle,
/// b ≠ a ; pas de doublon si un nœud est répété dans B.
pub fn same_name_edges<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, ids_a: &[NodeId], ids_b: &[NodeId], name_roles: &[NodeId]) -> Vec<(NodeId, NodeId)> {
    let mut by_key: FxHashMap<u64, Vec<NodeId>> = FxHashMap::default();
    for &node_id in ids_b {
        let key = name_key(reader, names, node_id, name_roles);
        if key != NO_NAME_KEY {
            let bucket = by_key.entry(key).or_default();
            if !bucket.contains(&node_id) {
                bucket.push(node_id);
            }
        }
    }
    let mut edges: Vec<(NodeId, NodeId)> = Vec::new();
    for &node_id in ids_a {
        let key = name_key(reader, names, node_id, name_roles);
        if key == NO_NAME_KEY {
            continue;
        }
        if let Some(bucket) = by_key.get(&key) {
            edges.extend(bucket.iter().filter(|&&other| other != node_id).map(|&other| (node_id, other)));
        }
    }
    edges
}

/// nodes_with_name — À quoi ça sert (D151) : tous les nœuds qui portent un texte, par les tables : les occurrences dont une partie d'un rôle
/// de `name_roles` vise la notion du texte (famille structure, et comptée pour les attributs d'un calque), et les nœuds que le texte nomme
/// dans une portée (`denote_in_calque` : la fonction `main`, la variable `x`) ; filtrés au sous-arbre de `within` s'il est donné.
/// Exemple : `nodes_with_name("x", &[attribut:nom], Some(a_py))` rend `[x_read, argument_1, argument_2, argument_3]` (quatre occurrences dans
/// `a.py`, pas celle de `b.py`) ; `nodes_with_name("f", &[attribut:nom], None)` rend `[f_def]`. Un texte inconnu rend `[]`.
/// Ce qu'elle fait : `Names::notion_of` ; pour chaque rôle et chacun de ses rangs (`with_ranks`), `sources_of_family` dans les deux
/// familles ; `Names::scoped_nodes_of` ; triés, sans doublon ; `in_calque_many` pour le filtre.
pub fn nodes_with_name<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, text: &str, name_roles: &[NodeId], within: Option<NodeId>) -> Vec<NodeId> {
    let layout = reader.layout();
    let mut found: Vec<NodeId> = Vec::new();
    if let Some(notion_node_id) = names.notion_of(text) {
        for &role_node_id in name_roles {
            for any_role_node_id in calque::with_ranks(reader, role_node_id) {
                for family in [layout.families.structure, layout.families.stats] {
                    found.extend(reader.sources_of_family(notion_node_id, family, any_role_node_id));
                }
            }
        }
    }
    found.extend(names.scoped_nodes_of(text).into_iter().map(|(_, node_id)| node_id));
    found.sort_unstable();
    found.dedup();
    if let Some(calque_node_id) = within {
        let mut subtree = crate::neighbors::Subtree::new(reader, calque_node_id);
        found.retain(|&node_id| subtree.contains(reader, node_id));
    }
    found
}

// ═══════════════════════════════════ D157 : le texte court d'un lot de nœuds ═══════════════════════════════════

/// cut_text — Ce qu'elle fait (D157) : la première ligne non vide d'un texte, débarrassée de ses blancs, coupée à `width` caractères : au-delà,
/// les `width − 1` premiers caractères suivis de « … » (la règle de `env.court` de Cortex : 60 caractères, « … » en soixantième).
pub fn cut_text(text: &str, width: usize) -> String {
    let line = text.trim().lines().next().unwrap_or("").trim();
    if line.chars().count() <= width {
        line.to_string()
    } else {
        let mut cut: String = line.chars().take(width.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// short_texts — À quoi ça sert (D157) : le texte court de N nœuds en une lecture : pour un nœud qui a une étendue, la première ligne de
/// son texte dans le fichier source (`source_of(fichier)`), coupée à `width` ; sinon son nom (ou le texte que la version lui a posé, par
/// `Names::name_of`) ; rien pour un nœud sans étendue ni nom (un appel neuf sans texte).
/// Exemple : `f` aux octets 0–23 de `a.py` (« def f(x):\n    return x\n ») rend `Some("def f(x):")` ; la notion « x » rend `Some("x")`.
/// Ce qu'elle fait : `Names::span_of`, la tranche d'octets (une coupe hors d'une frontière de caractère est lue en remplaçant les octets
/// invalides), `cut_text` ; sinon `Names::name_of`.
pub fn short_texts<'s, N: Names + ?Sized>(names: &N, source_of: impl Fn(NodeId) -> Option<&'s str>, node_ids: &[NodeId], width: usize) -> Vec<Option<String>> {
    node_ids
        .iter()
        .map(|&node_id| {
            if let Some((file_node_id, start, end)) = names.span_of(node_id)
                && let Some(source) = source_of(file_node_id)
                && (start as usize) <= (end as usize)
                && (end as usize) <= source.len()
            {
                let bytes = &source.as_bytes()[start as usize..end as usize];
                let text = String::from_utf8_lossy(bytes);
                return Some(cut_text(&text, width));
            }
            names.name_of(node_id).map(|name| cut_text(name, width))
        })
        .collect()
}

// ═══════════════════════════════════ D154 : la valeur la plus fréquente à chaque place d'une forme ═══════════════════════════════════

/// form_place_values — À quoi ça sert (D154) : pour la copie non ancrée (F4) : « à cette place de cette forme, quelles feuilles reviennent le
/// plus ? » — pour la forme `x.y(z)` (un appel d'attribut à un argument), la place 0 est le plus souvent `self`, `os`, `logging`.
/// Exemple : `form_place_values(&index, key_of(appel_1), 0, &[contexte], Some(3), None)` rend `([(x, 4)], 4)` : les quatre appels `f(x)` de
/// la fixture n'ont que `x` à la place 0 (la fonction `f` est un calque : pas une feuille) ; une place au-delà des feuilles rend `([], n)`.
/// Ce qu'elle fait : `nodes_of_form(key, sample)` (les `sample` premiers composés par id, tous si rien), `form_leaves` de chacun avec les
/// mêmes rôles fixés que l'index, la feuille à `place` comptée ; triées par compte décroissant puis id croissant, les k premières ; rend
/// aussi le nombre de composés lus.
#[allow(clippy::too_many_arguments)] // le lecteur, les noms, l'index, et les cinq paramètres de la question
pub fn form_place_values<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>) -> (Vec<(NodeId, Count)>, usize) {
    let compounds = index.nodes_of_form(key, sample);
    let mut counts: FxHashMap<NodeId, Count> = FxHashMap::default();
    for &compound_node_id in &compounds {
        if let Some(&leaf_node_id) = form_leaves(reader, names, compound_node_id, fixed_roles).get(place) {
            *counts.entry(leaf_node_id).or_insert(0) += 1;
        }
    }
    let mut values: Vec<(NodeId, Count)> = counts.into_iter().collect();
    values.sort_unstable_by_key(|&(node_id, count)| (Reverse(count), node_id));
    if let Some(k) = k {
        values.truncate(k);
    }
    (values, compounds.len())
}

// ═══════════════════════════════════ la façade : la base chargée et ses versions ═══════════════════════════════════

impl crate::Takalaya {
    /// node_lines — À quoi ça sert (D150) : les lignes de N nœuds de la base en un appel (voir `lines::node_lines`).
    /// Exemple : `node_lines(&[f, appel], &LinesQuery { depth_type: Some(fichier), ..Default::default() })`. Ce qu'elle fait : `node_lines`
    /// sur la mémoire, la façade pour les noms.
    pub fn node_lines(&self, node_ids: &[NodeId], query: &LinesQuery) -> NodeLines {
        node_lines(&self.memory, self, node_ids, query)
    }

    /// version_node_lines — Ce qu'elle fait (D150, D155 à D157) : les mêmes lignes à travers une version : un nœud neuf (un fait de P4, une
    /// occurrence créée) a sa ligne, une partie retirée ne compte plus ; les noms sont ceux que la version voit (`VersionNames`, D156 : un calque
    /// créé ou renommé dans la version, un texte posé par `version_set_text`, sinon la base) ; les drapeaux `FLAG_NEW`, `FLAG_REPLACED`,
    /// `FLAG_TOUCHED` (D157) disent ce que la version a fait du nœud.
    pub fn version_node_lines(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], query: &LinesQuery) -> Result<NodeLines, crate::TakalayaError> {
        let names = self.version_name_reader(version_id)?;
        let mut lines = node_lines(&self.version_reader(version_id)?, &names, node_ids, query);
        self.version_line_flags(version_id, &mut lines)?;
        Ok(lines)
    }

    /// name_keys — Ce qu'elle fait (D151) : la clé de nom de chaque nœud (voir `lines::name_key`).
    pub fn name_keys(&self, node_ids: &[NodeId], name_roles: &[NodeId]) -> Vec<u64> {
        name_keys(&self.memory, self, node_ids, name_roles)
    }

    /// version_name_keys — À quoi ça sert (D156) : la clé « même nom / même texte » à travers une version : un nœud NEUF de la version (un
    /// `nom` créé avec `attribut:nom: « version »`, un calque créé « g ») a la même clé que les nœuds de la base de même texte — c'est ce qui
    /// relie la valeur du but au nœud du fichier (F2 §6). Exemple : `version_name_keys(v, &[nom_neuf, nom_de_la_base], &[attribut:nom])` rend
    /// deux clés égales. Ce qu'elle fait : `name_keys` sur le pli, les noms par `VersionNames`.
    pub fn version_name_keys(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], name_roles: &[NodeId]) -> Result<Vec<u64>, crate::TakalayaError> {
        Ok(name_keys(&self.version_reader(version_id)?, &self.version_name_reader(version_id)?, node_ids, name_roles))
    }

    /// same_name_edges — Ce qu'elle fait (D151) : les paires (a, b) de même nom ou même texte (voir `lines::same_name_edges`).
    pub fn same_name_edges(&self, ids_a: &[NodeId], ids_b: &[NodeId], name_roles: &[NodeId]) -> Vec<(NodeId, NodeId)> {
        same_name_edges(&self.memory, self, ids_a, ids_b, name_roles)
    }

    /// version_same_name_edges — Ce qu'elle fait (D151, D156) : les mêmes paires à travers une version (les attributs écrits par la version
    /// comptent, les noms sont ceux que la version voit).
    pub fn version_same_name_edges(&self, version_id: crate::version::VersionId, ids_a: &[NodeId], ids_b: &[NodeId], name_roles: &[NodeId]) -> Result<Vec<(NodeId, NodeId)>, crate::TakalayaError> {
        Ok(same_name_edges(&self.version_reader(version_id)?, &self.version_name_reader(version_id)?, ids_a, ids_b, name_roles))
    }

    /// nodes_with_name — Ce qu'elle fait (D151) : les nœuds qui portent ce texte, dans le sous-arbre donné (voir `lines::nodes_with_name`).
    pub fn nodes_with_name(&self, text: &str, name_roles: &[NodeId], within: Option<NodeId>) -> Vec<NodeId> {
        nodes_with_name(&self.memory, self, text, name_roles, within)
    }

    /// version_nodes_with_name — À quoi ça sert (D156) : `nodes_with_name` à travers une version : le texte d'une note (« nom ») ou d'une
    /// valeur locale relié aux nœuds du code qui portent ce nom — ceux de la base ET ceux que la version a créés (une occurrence neuve dont
    /// `attribut:nom` vise la notion du texte ; un calque créé ou dénoté sous ce nom dans la version).
    /// Exemple : la version crée `nom{attribut:nom: x}` dans `a.py` : `version_nodes_with_name(v, "x", &[attribut:nom], Some(a_py))` rend les
    /// quatre occurrences de la base plus la neuve. Ce qu'elle fait : `nodes_with_name` sur le pli (les tables entrantes de la notion lues à
    /// travers la version) et `VersionNames::scoped_nodes_of` (la portée corrigée par les changements de noms de la version).
    pub fn version_nodes_with_name(&self, version_id: crate::version::VersionId, text: &str, name_roles: &[NodeId], within: Option<NodeId>) -> Result<Vec<NodeId>, crate::TakalayaError> {
        Ok(nodes_with_name(&self.version_reader(version_id)?, &self.version_name_reader(version_id)?, text, name_roles, within))
    }

    /// version_incoming_counts — Ce qu'elle fait (D155) : `incoming_counts` à travers une version (un fait neuf qui vise un nœud du code
    /// compte dans ses entrantes).
    pub fn version_incoming_counts(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], families: Option<&[u8]>) -> Result<Vec<usize>, crate::TakalayaError> {
        Ok(crate::neighbors::incoming_counts(&self.version_reader(version_id)?, node_ids, families))
    }

    /// version_node_names — À quoi ça sert (D155) : le nom de chaque nœud tel que la version le voit, en un appel (la colonne « nœud du nom »
    /// de `version_node_lines` se lit ensuite ici) : un calque créé dans la version, un nœud renommé, un texte posé, sinon le nom de la base.
    /// Exemple : `version_node_names(v, &[g_créé, f, appel])` rend `[Some("g"), Some("f"), None]`. Ce qu'elle fait : `VersionNames::name_of`.
    pub fn version_node_names(&self, version_id: crate::version::VersionId, node_ids: &[NodeId]) -> Result<Vec<Option<String>>, crate::TakalayaError> {
        let names = self.version_name_reader(version_id)?;
        Ok(node_ids.iter().map(|&node_id| names.name_of(node_id).map(str::to_string)).collect())
    }

    /// short_texts — À quoi ça sert (D157) : le texte court de chaque nœud, par lot : ce que `env.court` de Cortex reconstruit nœud par
    /// nœud (la première ligne de son étendue dans le texte source, coupée à `width` caractères). Exemple : `short_texts(&[f, appel_1, x], 60)`
    /// rend `[Some("def f(x):"), Some("f(x)"), Some("x")]`. Ce qu'elle fait : `lines::short_texts` sur la base (étendue → source ; sinon le nom).
    pub fn short_texts(&self, node_ids: &[NodeId], width: usize) -> Vec<Option<String>> {
        short_texts(self, |file_node_id| self.memory.source(file_node_id), node_ids, width)
    }

    /// version_short_texts — Ce qu'elle fait (D157) : `short_texts` à travers une version : un nœud de la base garde le texte de la base (la
    /// version ne réécrit pas les sources avant `fold_into`) ; un nœud neuf a le texte posé par `version_set_text`, sinon son nom de version.
    pub fn version_short_texts(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], width: usize) -> Result<Vec<Option<String>>, crate::TakalayaError> {
        let names = self.version_name_reader(version_id)?;
        Ok(short_texts(&names, |file_node_id| self.memory.source(file_node_id), node_ids, width))
    }

    /// form_place_values — Ce qu'elle fait (D154) : les valeurs les plus fréquentes à une place d'une forme (voir `lines::form_place_values`).
    pub fn form_place_values(&self, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>) -> (Vec<(NodeId, Count)>, usize) {
        form_place_values(&self.memory, self, index, key, place, fixed_roles, k, sample)
    }
}

// ═══════════════════════════════════ l'archive mappée ═══════════════════════════════════

impl crate::archive::ArchivedView {
    /// node_lines — Ce qu'elle fait (D150) : `lines::node_lines` sur le fichier mappé : sur `code-stdlib.rkyv`, 2 000 nœuds en moins d'une
    /// milliseconde (chiffre dans le rapport).
    pub fn node_lines(&self, node_ids: &[NodeId], query: &LinesQuery) -> NodeLines {
        node_lines(self, self, node_ids, query)
    }

    /// name_keys — Ce qu'elle fait (D151) : `lines::name_keys` sur l'archive.
    pub fn name_keys(&self, node_ids: &[NodeId], name_roles: &[NodeId]) -> Vec<u64> {
        name_keys(self, self, node_ids, name_roles)
    }

    /// same_name_edges — Ce qu'elle fait (D151) : `lines::same_name_edges` sur l'archive.
    pub fn same_name_edges(&self, ids_a: &[NodeId], ids_b: &[NodeId], name_roles: &[NodeId]) -> Vec<(NodeId, NodeId)> {
        same_name_edges(self, self, ids_a, ids_b, name_roles)
    }

    /// nodes_with_name — Ce qu'elle fait (D151) : `lines::nodes_with_name` sur l'archive.
    pub fn nodes_with_name(&self, text: &str, name_roles: &[NodeId], within: Option<NodeId>) -> Vec<NodeId> {
        nodes_with_name(self, self, text, name_roles, within)
    }

    /// form_place_values — Ce qu'elle fait (D154) : `lines::form_place_values` sur l'archive, avec un index construit (`form_index`) ou relu
    /// (`FormIndex::open`) pour cette base.
    pub fn form_place_values(&self, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>) -> (Vec<(NodeId, Count)>, usize) {
        form_place_values(self, self, index, key, place, fixed_roles, k, sample)
    }

    /// short_texts — Ce qu'elle fait (D157) : `lines::short_texts` sur l'archive (les sources lues dans le fichier mappé).
    pub fn short_texts(&self, node_ids: &[NodeId], width: usize) -> Vec<Option<String>> {
        short_texts(self, |file_node_id| self.source(file_node_id), node_ids, width)
    }
}

// ═══════════════════════════════════ plusieurs archives : les ids globaux ═══════════════════════════════════

/// Les lignes de `Archives` : les mêmes champs en `u64` (ids globaux `base << 40 | id`, D60 ; un rôle ou un type de schéma garde l'id de sa
/// base, D137 : comparer par `name`), les attributs en paires `u64`, les offsets en `u32`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlobalNodeLines {
    pub lines: Vec<u64>,
    pub attributes: Vec<u64>,
    pub offsets: Vec<u32>,
    /// D157 : N × K comptes entrants (des entiers, pas des ids : `u32`).
    pub incoming: Vec<u32>,
}

impl GlobalNodeLines {
    /// pack — Ce qu'elle fait : quatre `bytes` : `uint64` (lignes, N × 14), `uint64` (attributs, M × 2), `uint32` (offsets, N + 1), `uint32`
    /// (`incoming`, N × K, D157).
    pub fn pack(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
        (pack_u64(&self.lines), pack_u64(&self.attributes), pack_u32(&self.offsets), pack_u32(&self.incoming))
    }
}

impl crate::archive::Archives {
    /// node_lines — Ce qu'elle fait (D150) : les lignes de nœuds de plusieurs bases, en ids globaux (`GlobalLinesQuery` : les rôles et le type
    /// de la requête sont globaux, traduits par le nom dans la base de chaque nœud, D137) ; les champs qui sont des nœuds sont globalisés ; un
    /// id hors des bases rend une ligne à 0.
    pub fn node_lines(&self, global_ids: &[u64], query: &GlobalLinesQuery) -> GlobalNodeLines {
        let mut out = GlobalNodeLines { lines: Vec::with_capacity(global_ids.len() * LINE_FIELDS), attributes: Vec::new(), offsets: Vec::with_capacity(global_ids.len() + 1), incoming: Vec::new() };
        out.offsets.push(0);
        let (mut local_structure, mut local_attributes, mut local_names, mut local_incoming) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut cached_base: Option<usize> = None;
        let mut has_structure = false;
        let mut depth_type: Option<NodeId> = None;
        for &global_id in global_ids {
            let Some((base_index, view, local_id)) = self.home(global_id) else {
                let mut line = [0u64; LINE_FIELDS];
                line[F_ID] = global_id;
                out.lines.extend_from_slice(&line);
                out.offsets.push((out.attributes.len() / 2) as u32);
                out.incoming.extend(std::iter::repeat_n(0u32, query.incoming_roles.len()));
                continue;
            };
            if cached_base != Some(base_index) {
                local_structure.clear();
                local_attributes.clear();
                local_names.clear();
                local_incoming.clear();
                // un rôle demandé qui n'existe pas dans cette base garde sa colonne (à 0) : la colonne k est toujours le rôle k de la requête
                local_incoming.extend(query.incoming_roles.iter().map(|&global_role| self.localize_entry(base_index, global_role).unwrap_or(0)));
                if let Some(roles) = &query.structure_roles {
                    local_structure.extend(roles.iter().filter_map(|&global_role| self.localize_entry(base_index, global_role)));
                }
                local_attributes.extend(query.attribute_roles.iter().filter_map(|&global_role| self.localize_entry(base_index, global_role)));
                local_names.extend(query.name_roles.iter().filter_map(|&global_role| self.localize_entry(base_index, global_role)));
                has_structure = query.structure_roles.is_some();
                depth_type = query.depth_type.and_then(|t| self.localize_entry(base_index, t));
                cached_base = Some(base_index);
            }
            let local_query = LinesQuery { incoming_roles: &local_incoming, structure_roles: if has_structure { Some(&local_structure) } else { None }, attribute_roles: &local_attributes, name_roles: &local_names, depth_type };
            let lines = view.node_lines(&[local_id], &local_query);
            out.incoming.extend_from_slice(lines.incoming_of(0));
            let line = lines.line(0);
            let mut global_line = [0u64; LINE_FIELDS];
            for (field, &value) in line.iter().enumerate() {
                global_line[field] = match field {
                    F_ID => global_id,
                    F_TYPE | F_PARENT | F_ROLE | F_CALQUE | F_NAME_NODE | F_SPAN_FILE if value != 0 => self.globalize(base_index, value),
                    _ => value as u64,
                };
            }
            out.lines.extend_from_slice(&global_line);
            for (role_node_id, value_node_id) in lines.attributes_of(0) {
                out.attributes.push(self.globalize(base_index, role_node_id));
                out.attributes.push(self.globalize(base_index, value_node_id));
            }
            out.offsets.push((out.attributes.len() / 2) as u32);
        }
        out
    }

    /// name_keys — Ce qu'elle fait (D151) : la clé de nom de chaque id global, calculée dans sa base (la clé est l'empreinte du TEXTE : la même
    /// d'une base à l'autre) ; un id hors des bases rend 0.
    pub fn name_keys(&self, global_ids: &[u64], name_roles: &[u64]) -> Vec<u64> {
        global_ids
            .iter()
            .map(|&global_id| match self.home(global_id) {
                Some((base_index, view, local_id)) => {
                    let local_roles: Vec<NodeId> = name_roles.iter().filter_map(|&r| self.localize_entry(base_index, r)).collect();
                    let key = name_key(view, view, local_id, &local_roles);
                    if key & (1 << 63) != 0 { (1 << 63) | compose_key(base_index, key) } else { key }
                }
                None => NO_NAME_KEY,
            })
            .collect()
    }

    /// same_name_edges — Ce qu'elle fait (D151) : les paires (a, b) de même nom ou même texte, à travers les bases (une valeur du but dans la
    /// base de la tâche appariée aux nœuds de la stdlib).
    pub fn same_name_edges(&self, ids_a: &[u64], ids_b: &[u64], name_roles: &[u64]) -> Vec<(u64, u64)> {
        let keys_b = self.name_keys(ids_b, name_roles);
        let mut by_key: FxHashMap<u64, Vec<u64>> = FxHashMap::default();
        for (&node_id, &key) in ids_b.iter().zip(&keys_b) {
            if key != NO_NAME_KEY {
                let bucket = by_key.entry(key).or_default();
                if !bucket.contains(&node_id) {
                    bucket.push(node_id);
                }
            }
        }
        let mut edges: Vec<(u64, u64)> = Vec::new();
        for (&node_id, key) in ids_a.iter().zip(self.name_keys(ids_a, name_roles)) {
            if key == NO_NAME_KEY {
                continue;
            }
            if let Some(bucket) = by_key.get(&key) {
                edges.extend(bucket.iter().filter(|&&other| other != node_id).map(|&other| (node_id, other)));
            }
        }
        edges
    }

    /// nodes_with_name — Ce qu'elle fait (D151) : les nœuds qui portent ce texte dans chaque base (ou dans la base de `within` seulement), en
    /// ids globaux, base par base.
    pub fn nodes_with_name(&self, text: &str, name_roles: &[u64], within: Option<u64>) -> Vec<u64> {
        let mut found: Vec<u64> = Vec::new();
        for base_index in 0..self.base_count() {
            let Some(view) = self.view(base_index) else { continue };
            let local_within = match within {
                Some(global_within) => match self.home(global_within) {
                    Some((home_index, _, local_id)) if home_index == base_index => Some(local_id),
                    _ => continue,
                },
                None => None,
            };
            let local_roles: Vec<NodeId> = name_roles.iter().filter_map(|&r| self.localize_entry(base_index, r)).collect();
            found.extend(view.nodes_with_name(text, &local_roles, local_within).into_iter().map(|node_id| self.globalize(base_index, node_id)));
        }
        found
    }

    /// short_texts — Ce qu'elle fait (D157) : le texte court de chaque id global, lu dans sa base ; un id hors des bases rend rien.
    pub fn short_texts(&self, global_ids: &[u64], width: usize) -> Vec<Option<String>> {
        global_ids.iter().map(|&global_id| self.home(global_id).and_then(|(_, view, local_id)| view.short_texts(&[local_id], width).remove(0))).collect()
    }
}

/// La requête de `Archives::node_lines` : les mêmes champs que `LinesQuery`, en ids globaux (traduits par le nom dans chaque base, D137).
#[derive(Clone, Debug, Default)]
pub struct GlobalLinesQuery {
    /// D157 : les rôles dont on compte les entrantes (ids globaux, traduits par le nom).
    pub incoming_roles: Vec<u64>,
    pub structure_roles: Option<Vec<u64>>,
    pub attribute_roles: Vec<u64>,
    pub name_roles: Vec<u64>,
    pub depth_type: Option<u64>,
}

/// compose_key — Ce qu'elle fait : une clé propre à une base (bit 63 levé) rendue propre à la base dans `Archives` : l'indice de la base dans
/// les bits 40 à 62.
fn compose_key(base_index: usize, key: u64) -> u64 {
    ((base_index as u64) << 40) | (key & ((1u64 << 40) - 1))
}

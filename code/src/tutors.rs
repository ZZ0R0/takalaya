//! Les lectures demandées par les tuteurs de Cortex (3 novembre 2026, D160 à D174). Un tuteur, à un pas du travail, rend une liste fermée
//! d'options avec un score (`docs/PLAN-TUTEUR.md` de Cortex) ; les 92 tuteurs des groupes C0, G1 à G8 ont tout calculé en Python faute de
//! ces lectures. Tout est générique sur le trait `Read` (la base chargée, le pli d'une version, l'archive mappée) et sur `Names` (les noms
//! et les étendues) ; les façades (`Takalaya`, `ArchivedView`, les versions) sont en bas du fichier et dans `archive_version.rs`.
//!
//! Le cas réel (`code-cortex.rkyv`) : la fonction `cle` (#304588, `interface_jeu.py`) a 226 liens entrants `appelle` (famille comptée)
//! depuis des `appel` ; `callers(cle, appelle)` rendait `[]` (il ne lisait que les parties des composés) et rend maintenant ces 226 appels
//! avec la fonction qui contient chacun (D160) ; son paramètre `texte` (#304592) a deux renvois `référence` entrants : l'occurrence du nom à
//! la déclaration (`contexte: paramètre`, ligne 136) et une lecture (`contexte: lecture`, ligne 139) : `name_uses([texte], …)` les rend en un
//! appel (D165), et `unread_names(cle, …)` ne le rend pas (il est lu, D166).
use crate::calque;
use crate::form::{calque_leaf_key, form_key, form_leaves, FormIndex, Names, StableHasher, LEAF_KEY};
use crate::layer::{Layer, Read};
use crate::lines::{name_carrier, text_key, NO_NAME_KEY};
use crate::neighbors::Subtree;
use crate::reserved::{is_reserved_role, DANS, OCTET, RANG};
use crate::{Count, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Reverse;

/// live_link — Ce qu'elle fait : vrai si l'arête (source, famille, rôle, cible) existe avec un compte positif (une source de la table
/// entrante peut garder une entrée à 0 : un lien retiré par `version_set(…, 0)`). La table sortante d'une occurrence est courte (≈ 5 arêtes).
fn live_link<R: Read + ?Sized>(reader: &R, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
    reader.links_of_family(source_node_id, family, role_node_id).iter().any(|&(node_id, count)| node_id == target_node_id && count > 0)
}

/// SubtreeFilter — le filtre « dans ce sous-arbre, hors de ces sous-arbres » que plusieurs lectures partagent (le trou d'un exercice exclu,
/// D146 ; les fichiers de dev / test exclus de la copie, G2).
struct SubtreeFilter {
    within: Option<Subtree>,
    excluded: Vec<Subtree>,
}

impl SubtreeFilter {
    /// new — Ce qu'elle fait : un `Subtree` pour `within` et un par sous-arbre exclu.
    fn new<R: Read + ?Sized>(reader: &R, within: Option<NodeId>, excluded: &[NodeId]) -> SubtreeFilter {
        SubtreeFilter { within: within.map(|calque_node_id| Subtree::new(reader, calque_node_id)), excluded: excluded.iter().map(|&calque_node_id| Subtree::new(reader, calque_node_id)).collect() }
    }
    /// keeps — Exemple : avec `within = a.py` et `excluded = [f]`, l'appel `f(x)` de `a.py` est gardé, la lecture de `x` dans `f` non.
    /// Ce qu'elle fait : dans `within` (s'il est donné) et dans aucun exclu.
    fn keeps<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId) -> bool {
        if let Some(within) = &mut self.within
            && !within.contains(reader, node_id)
        {
            return false;
        }
        !self.excluded.iter_mut().any(|subtree| subtree.contains(reader, node_id))
    }
}

/// LineIndex — les numéros de ligne d'un octet, fichier par fichier : la table des fins de ligne de chaque source lue une fois.
struct LineIndex<'s, F: Fn(NodeId) -> Option<&'s str>> {
    source_of: F,
    newlines: FxHashMap<NodeId, Option<Vec<u32>>>,
}

impl<'s, F: Fn(NodeId) -> Option<&'s str>> LineIndex<'s, F> {
    fn new(source_of: F) -> Self {
        LineIndex { source_of, newlines: FxHashMap::default() }
    }
    /// line — Exemple : l'octet 21 de « def f(x):\n    return x\n » est à la ligne 2. Ce qu'elle fait : 1 + le nombre de « \n » avant
    /// l'octet ; 0 si le fichier n'a pas de source.
    fn line(&mut self, file_node_id: NodeId, start: u32) -> u32 {
        let source_of = &self.source_of;
        let newlines = self.newlines.entry(file_node_id).or_insert_with(|| source_of(file_node_id).map(|text| text.bytes().enumerate().filter(|&(_, byte)| byte == b'\n').map(|(index, _)| index as u32).collect()));
        match newlines {
            Some(offsets) => 1 + offsets.partition_point(|&offset| offset < start) as u32,
            None => 0,
        }
    }
}

// ═══════════════════════════════════ D160 : `callers` lit aussi les liens ═══════════════════════════════════

/// callers_of — À quoi ça sert (D160) : « qui tient ce nœud à ce rôle ? » : les composés qui l'ont en partie à ce rôle (ou à un de ses
/// rangs), ET les sources d'un lien compté de ce rôle vers lui — l'arête `appel →appelle→ fonction` que l'analyseur de Cortex écrit est un
/// lien compté, pas une partie : `callers(cle, appelle)` rendait `[]` sur `code-cortex.rkyv` alors que `sources_in_family(cle, stats,
/// appelle)` trouvait 226 appels (G1). Chacun avec le calque qui le contient.
/// Exemple : `callers(f, fonction)` rend les quatre `appel{fonction: f}` ; `callers(f, appelle)` rend les appels qui ont `appelle→ f`.
/// Ce qu'elle fait : pour le rôle et chacun de ses rangs : `occurrences(cible, rôle)` (le miroir des composés) et les sources vivantes de la
/// tranche (comptée, rôle), hors composés retirés — sauf quand la cible est un type du schéma (la projection D44 `notion →rôle→ type` n'est
/// pas un appelant) ;
/// triés par id, sans doublon ; chacun avec `calque::parent`.
pub fn callers_of<R: Read + ?Sized>(reader: &R, target_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Option<NodeId>)> {
    let stats = reader.layout().families.stats;
    let target_is_type = calque::is_schema_type(reader, target_node_id);
    let mut source_node_ids: Vec<NodeId> = Vec::new();
    for any_role_node_id in calque::with_ranks(reader, role_node_id) {
        source_node_ids.extend(reader.occurrences(target_node_id, any_role_node_id));
        if !target_is_type {
            source_node_ids.extend(reader.sources_of_family(target_node_id, stats, any_role_node_id).into_iter().filter(|&source_node_id| {
                // un composé retiré (compte 0, `version_retire`) garde ses liens : il n'appelle plus
                live_link(reader, source_node_id, stats, any_role_node_id, target_node_id) && !(reader.is_compound(source_node_id) && reader.compound_count(source_node_id).unwrap_or(0) == 0)
            }));
        }
    }
    source_node_ids.sort_unstable();
    source_node_ids.dedup();
    source_node_ids.into_iter().map(|source_node_id| (source_node_id, calque::parent(reader, source_node_id))).collect()
}

// ═══════════════════════════════════ D161 : le texte d'un nœud ═══════════════════════════════════

/// node_source — À quoi ça sert (D161) : le texte source d'un nœud quelconque — une fonction, une classe, un appel — tranché dans le texte de
/// son fichier par son étendue, EN OCTETS (les étendues sont des octets ; découper une chaîne Python par ces nombres se trompe dès le premier
/// caractère accentué : G1). `source(calque)` ne rend que le texte d'un fichier.
/// Exemple : `node_source(f)` sur `a.py` (« def f(x):\n    return x\nf(x)… », f aux octets 0–23) rend « def f(x):\n    return x\n » ;
/// `node_source(a.py)` rend tout le fichier ; une notion sans étendue rend rien.
/// Ce qu'elle fait : le texte propre du nœud s'il en a un (un fichier) ; sinon son étendue, le texte du fichier, la tranche d'octets (une
/// coupe hors d'une frontière de caractère est lue en remplaçant les octets invalides).
pub fn node_source<'s>(node_id: NodeId, span: Option<(NodeId, u32, u32)>, source_of: impl Fn(NodeId) -> Option<&'s str>) -> Option<String> {
    if let Some(text) = source_of(node_id) {
        return Some(text.to_string());
    }
    let (file_node_id, start, end) = span?;
    let text = source_of(file_node_id)?;
    let bytes = text.as_bytes().get(start as usize..end as usize)?;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

// ═══════════════════════════════════ D164 : les k liens les plus forts ═══════════════════════════════════

/// links_top — À quoi ça sert (D164) : les k liens les plus forts d'un nœud dans un rôle, triés : le compte de succession de C0 (« après
/// `x.strip()`, `split` 32 %, `lower` 22 % ») lit les cinq premiers des 9 994 liens du contexte d'ordre 0, sans les trier en Python.
/// Exemple : `links_top(contexte, stats, suivi_de, Some(2))` rend `[(split, 120), (lower, 82)]` ; `k = None` : tous, triés.
/// Ce qu'elle fait : `links_of_family`, les comptes positifs ; la sélection des k premiers (`select_nth_unstable`, sans trier le reste), puis
/// le tri par compte décroissant, puis id croissant.
pub fn links_top<R: Read + ?Sized>(reader: &R, source_node_id: NodeId, family: u8, role_node_id: NodeId, k: Option<usize>) -> Vec<(NodeId, Count)> {
    let mut links: Vec<(NodeId, Count)> = reader.links_of_family(source_node_id, family, role_node_id).into_iter().filter(|&(_, count)| count > 0).collect();
    let order = |&(node_id, count): &(NodeId, Count)| (Reverse(count), node_id);
    if let Some(k) = k
        && k < links.len()
    {
        if k == 0 {
            return Vec::new();
        }
        links.select_nth_unstable_by_key(k - 1, order);
        links.truncate(k);
    }
    links.sort_unstable_by_key(order);
    links
}

// ═══════════════════════════════════ D165 : les usages d'un nom ═══════════════════════════════════

/// Un usage d'un symbole (D165) : l'occurrence qui le renvoie, son contexte (la valeur de sa partie de contexte : la notion « lecture »,
/// « écriture », « paramètre »… ; 0 sans), son étendue et sa ligne (0 sans source).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameUse {
    pub symbol: NodeId,
    pub occurrence: NodeId,
    pub context: NodeId,
    pub file: NodeId,
    pub start: u32,
    pub line: u32,
}

/// La question de `name_uses` : les rôles du renvoi et du contexte (D56 : takalaya ne connaît ni « référence » ni « contexte »), les rôles
/// par lesquels un autre nom mène au symbole (`importe` : `from a import f as g` ; `g` →importe→ f), et le filtre de sous-arbres.
#[derive(Clone, Copy, Debug, Default)]
pub struct UsesQuery<'q> {
    pub reference_role: NodeId,
    pub context_role: NodeId,
    pub through_roles: &'q [NodeId],
    pub within: Option<NodeId>,
    pub excluded: &'q [NodeId],
}

/// The bound of the walk through `through_roles` (a chain of re-exports).
const THROUGH_DEPTH: usize = 8;

/// name_uses — À quoi ça sert (D165) : toutes les occurrences qui renvoient à un symbole (une variable, un paramètre, une fonction), avec
/// leur contexte et leur ligne, dans un sous-arbre et hors d'autres : le signe « lié et jamais lu » (G2 cas 6), le nom mort (G3 cas 14, G7
/// cas 2 et 3), les lectures à renommer (G1b cas 18 : « toutes les lectures qui résolvent vers ce nœud », ce que `usages_lies` refaisait en
/// Python). Une version voit ses occurrences neuves (un renvoi écrit par `version_accumulate`) et ne voit plus ses composés retirés.
/// Exemple (`code-cortex.rkyv`) : `name_uses([texte de cle], {référence, attribut:contexte})` rend deux usages : `(texte, #304590,
/// «paramètre», ligne 136)`, `(texte, …, «lecture», ligne 139)` ; avec `through_roles = [importe]`, les lectures des noms importés sous un
/// autre nom en plus.
/// Ce qu'elle fait : pour chaque symbole, les porteurs (lui, puis les sources de `through_roles` de proche en proche, 8 pas au plus) ; pour
/// chaque porteur, les sources vivantes de (comptée, référence) et de (structure, référence) ; le filtre `within` / `excluded` ; le contexte =
/// la partie `context_role` de l'occurrence (ou son lien compté) ; l'étendue (`Names::span_of`) et la ligne ; triés par (rang du symbole
/// demandé, fichier, octet, occurrence), sans doublon.
pub fn name_uses<'s, R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, source_of: impl Fn(NodeId) -> Option<&'s str>, symbols: &[NodeId], query: &UsesQuery) -> Vec<NameUse> {
    let layout = reader.layout();
    let (structure, stats) = (layout.families.structure, layout.families.stats);
    let mut filter = SubtreeFilter::new(reader, query.within, query.excluded);
    let mut lines = LineIndex::new(source_of);
    let mut uses: Vec<(usize, NameUse)> = Vec::new();
    let mut seen: FxHashSet<(NodeId, NodeId)> = FxHashSet::default();
    for (rank, &symbol_node_id) in symbols.iter().enumerate() {
        let mut carriers = vec![symbol_node_id];
        let mut known: FxHashSet<NodeId> = carriers.iter().copied().collect();
        let mut frontier = carriers.clone();
        for _ in 0..THROUGH_DEPTH {
            let mut next = Vec::new();
            for &carrier_node_id in &frontier {
                for &through_role_node_id in query.through_roles {
                    for family in [structure, stats] {
                        for source_node_id in reader.sources_of_family(carrier_node_id, family, through_role_node_id) {
                            if known.insert(source_node_id) {
                                next.push(source_node_id);
                            }
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            carriers.extend_from_slice(&next);
            frontier = next;
        }
        for &carrier_node_id in &carriers {
            for family in [stats, structure] {
                for occurrence_node_id in reader.sources_of_family(carrier_node_id, family, query.reference_role) {
                    if !seen.insert((symbol_node_id, occurrence_node_id)) || !live_link(reader, occurrence_node_id, family, query.reference_role, carrier_node_id) {
                        continue;
                    }
                    if reader.is_compound(occurrence_node_id) && reader.compound_count(occurrence_node_id).unwrap_or(0) == 0 {
                        continue; // un composé retiré par la version
                    }
                    if !filter.keeps(reader, occurrence_node_id) {
                        continue;
                    }
                    let context = reader.part(occurrence_node_id, query.context_role).or_else(|| reader.first_link_of_family(occurrence_node_id, stats, query.context_role)).unwrap_or(0);
                    let (file, start, line) = match names.span_of(occurrence_node_id) {
                        Some((file_node_id, start, _)) => (file_node_id, start, lines.line(file_node_id, start)),
                        None => (0, 0, 0),
                    };
                    uses.push((rank, NameUse { symbol: symbol_node_id, occurrence: occurrence_node_id, context, file, start, line }));
                }
            }
        }
    }
    uses.sort_unstable_by_key(|(rank, name_use)| (*rank, name_use.file, name_use.start, name_use.occurrence));
    uses.into_iter().map(|(_, name_use)| name_use).collect()
}

// ═══════════════════════════════════ D166 : les noms écrits et jamais lus ═══════════════════════════════════

/// unread_symbols — À quoi ça sert (D166) : parmi les noms de la portée propre d'un calque, ceux qui ont au moins un usage et aucun dans un
/// contexte de lecture : la variable écrite jamais lue, le paramètre jamais lu (G7 : « l'argument retiré » ; G1 cas 20 ; G3 cas 14 : le nom
/// mort). Dans une version : après le retrait de la seule lecture de `x`, `x` devient un nom mort.
/// Exemple : dans `def f(x): return x`, rien ; dans la version où `return x` est retiré, `[("x", le paramètre, 1)]`.
/// Ce qu'elle fait : pour chaque (texte, symbole) de `scope`, `name_uses` ; gardé si la liste n'est pas vide et qu'aucun contexte n'est dans
/// `read_contexts` ; rend (texte, symbole, nombre d'usages), dans l'ordre de `scope`.
pub fn unread_symbols<'s, R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, source_of: impl Fn(NodeId) -> Option<&'s str> + Copy, scope: &[(String, NodeId)], query: &UsesQuery, read_contexts: &[NodeId]) -> Vec<(String, NodeId, usize)> {
    scope
        .iter()
        .filter_map(|(text, symbol_node_id)| {
            let uses = name_uses(reader, names, source_of, &[*symbol_node_id], query);
            (!uses.is_empty() && uses.iter().all(|name_use| !read_contexts.contains(&name_use.context))).then(|| (text.clone(), *symbol_node_id, uses.len()))
        })
        .collect()
}

/// own_scope — Ce qu'elle fait (D166) : les (texte, nœud) que `visible_names(calque)` rend pour le calque lui-même (le premier étage), sans
/// l'ombre des étages au-dessus.
pub fn own_scope(visible: Vec<crate::calque::VisibleName>, calque_node_id: NodeId) -> Vec<(String, NodeId)> {
    visible.into_iter().filter(|(_, _, scope_node_id)| *scope_node_id == calque_node_id).map(|(text, node_id, _)| (text, node_id)).collect()
}

// ═══════════════════════════════════ D167 : la valeur d'une place, sous conditions ═══════════════════════════════════

/// La question de `form_place_values_where` (D167) : des feuilles fixées (place, nœud), un sous-arbre, des sous-arbres exclus.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaceQuery<'q> {
    pub conditions: &'q [(usize, NodeId)],
    pub within: Option<NodeId>,
    pub excluded: &'q [NodeId],
}

/// form_place_values_where — À quoi ça sert (D167) : `form_place_values` (D154) restreint : « à la place 2 des appels dont la feuille 0 est
/// `open`, hors des fichiers de dev / test » (G2 cas 7 : la clé de forme abstrait l'appelé, la condition le remet) ; « les entiers de CE
/// fichier » (G4 cas 15 : `within = fichier`).
/// Exemple : la fixture, forme `f(x)` : `conditions = [(0, x)]`, place 0 → `([(x, 4)], 4)` ; `within = b.py` → `([(x, 1)], 1)` ;
/// `conditions = [(0, y)]` → `([], 0)`.
/// Ce qu'elle fait : `nodes_of_form(key, sample)` (l'échantillon est pris AVANT les filtres) ; pour chaque composé gardé par le filtre de
/// sous-arbres, `form_leaves` ; gardé si chaque condition tient ; la feuille à `place` comptée ; triées par compte décroissant puis id ; rend
/// aussi le nombre de composés retenus.
#[allow(clippy::too_many_arguments)] // le lecteur, les noms, l'index, et les six paramètres de la question
pub fn form_place_values_where<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>, query: &PlaceQuery) -> (Vec<(NodeId, Count)>, usize) {
    let mut filter = SubtreeFilter::new(reader, query.within, query.excluded);
    let mut counts: FxHashMap<NodeId, Count> = FxHashMap::default();
    let mut retained = 0usize;
    for compound_node_id in index.nodes_of_form(key, sample) {
        if !filter.keeps(reader, compound_node_id) {
            continue;
        }
        let leaves = form_leaves(reader, names, compound_node_id, fixed_roles);
        if !query.conditions.iter().all(|&(condition_place, node_id)| leaves.get(condition_place) == Some(&node_id)) {
            continue;
        }
        retained += 1;
        if let Some(&leaf_node_id) = leaves.get(place) {
            *counts.entry(leaf_node_id).or_insert(0) += 1;
        }
    }
    let mut values: Vec<(NodeId, Count)> = counts.into_iter().collect();
    values.sort_unstable_by_key(|&(node_id, count)| (Reverse(count), node_id));
    if let Some(k) = k {
        values.truncate(k);
    }
    (values, retained)
}

// ═══════════════════════════════════ D168 : la forme d'une suite d'instructions ═══════════════════════════════════

/// node_form_key — Ce qu'elle fait (D168) : la clé de forme d'un nœud quelconque : un composé, `form_key` ; un calque (une fonction dans un
/// corps), l'empreinte de son type ; une notion, `LEAF_KEY`.
pub fn node_form_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_id: NodeId, fixed_roles: &[NodeId]) -> u64 {
    if let Some(key) = form_key(reader, names, node_id, fixed_roles) {
        return key;
    }
    if calque::is_calque(reader, node_id) {
        return calque_leaf_key(reader, names, node_id);
    }
    LEAF_KEY
}

/// sequence_form_key — À quoi ça sert (D168) : la forme d'une SUITE d'instructions sœurs (le corps d'une branche, une fenêtre de trois
/// instructions) en une clé : deux branches `if mode == "a": x = 1; log(x)` et `elif mode == "b": y = 2; log(y)` ont la même clé (G4 cas
/// 19 : l'analogie entre branches sœurs ; G3 cas 40 : les doublons à factoriser), là où `form_key` ne prenait qu'un composé.
/// Exemple : `sequence_form_key([appel_1, appel_2])` = `sequence_form_key([appel_3, appel_4])` (quatre `f(x)`) ≠ `sequence_form_key([appel_1])`.
/// Ce qu'elle fait : l'empreinte de « sequence », de la longueur et de la clé de chaque nœud dans l'ordre (`node_form_key`).
pub fn sequence_form_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_ids: &[NodeId], fixed_roles: &[NodeId]) -> u64 {
    let mut hasher = StableHasher::new();
    hasher.bytes(b"sequence");
    hasher.u64(node_ids.len() as u64);
    for &node_id in node_ids {
        hasher.u64(node_form_key(reader, names, node_id, fixed_roles));
    }
    hasher.finish()
}

/// body_of — Ce qu'elle fait (D168) : les enfants d'un corps dans l'ordre des rangs : les parties d'un composé (structure) ou les liens comptés
/// vivants d'un calque dont le rôle est un rang de `body_role` (`corps#1`, `corps#2`…) ; le rang lu dans le nom du rôle après « # ».
pub fn body_of<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, parent_node_id: NodeId, body_role_node_id: NodeId) -> Vec<NodeId> {
    let layout = reader.layout();
    let mut ranked: Vec<(u32, NodeId)> = Vec::new();
    for rank_role_node_id in calque::with_ranks(reader, body_role_node_id) {
        let rank = if rank_role_node_id == body_role_node_id { 0 } else { names.name_of(rank_role_node_id).and_then(|name| name.rsplit_once('#')).and_then(|(_, rank)| rank.parse::<u32>().ok()).unwrap_or(0) };
        let mut children: Vec<NodeId> = reader.links_of_family(parent_node_id, layout.families.structure, rank_role_node_id).into_iter().filter(|&(_, count)| count > 0).map(|(node_id, _)| node_id).collect();
        if !reader.is_compound(parent_node_id) {
            children.extend(reader.links_of_family(parent_node_id, layout.families.stats, rank_role_node_id).into_iter().filter(|&(node_id, count)| count > 0 && !calque::is_schema_type(reader, node_id)).map(|(node_id, _)| node_id));
        }
        ranked.extend(children.into_iter().map(|node_id| (rank, node_id)));
    }
    ranked.sort_unstable();
    ranked.dedup();
    ranked.into_iter().map(|(_, node_id)| node_id).collect()
}

/// body_window_keys — À quoi ça sert (D168) : les clés de toutes les fenêtres de `width` instructions consécutives d'un corps (l'index des
/// formes « par fenêtre » de G3 cas 40) : deux fenêtres de même clé sont deux blocs de même forme.
/// Exemple : le corps `[a, b, c]`, `width = 2` → `([a, b, c], [clé(a, b), clé(b, c)])`. Ce qu'elle fait : `body_of`, puis
/// `sequence_form_key` de chaque fenêtre.
pub fn body_window_keys<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, parent_node_id: NodeId, body_role_node_id: NodeId, width: usize, fixed_roles: &[NodeId]) -> (Vec<NodeId>, Vec<u64>) {
    let children = body_of(reader, names, parent_node_id, body_role_node_id);
    let keys = if width == 0 { Vec::new() } else { children.windows(width).map(|window| sequence_form_key(reader, names, window, fixed_roles)).collect() };
    (children, keys)
}

// ═══════════════════════════════════ D169 : la clé de nom souple, les noms d'un calque ═══════════════════════════════════

/// loose_text — Ce qu'elle fait (D169) : un texte réduit à ses lettres et chiffres, en minuscules : `DefaultValue`, `default_value`,
/// `DEFAULT_VALUE`, `default-value` → « defaultvalue ».
pub fn loose_text(text: &str) -> String {
    text.chars().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// loose_text_key — Ce qu'elle fait (D169) : `text_key(loose_text(texte))` ; un texte sans lettre ni chiffre rend `NO_NAME_KEY`.
pub fn loose_text_key(text: &str) -> u64 {
    let loose = loose_text(text);
    if loose.is_empty() { NO_NAME_KEY } else { text_key(&loose) }
}

/// loose_name_key — À quoi ça sert (D169) : la clé « même nom à la casse et aux séparateurs près » d'un nœud (G4b cas 19 : la constante
/// `DEFAULT_VALUE` d'une branche et le paramètre `default_value`) : la règle de `name_key` (D151), sur le texte réduit.
/// Exemple : la notion « DefaultValue » et l'occurrence `default_value` ont la même clé souple ; `name_key` les distingue.
/// Ce qu'elle fait : `name_carrier` (la valeur du premier rôle de nom, sinon le nœud), son nom, `loose_text_key` ; sans nom, `NO_NAME_KEY`.
pub fn loose_name_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_id: NodeId, name_roles: &[NodeId]) -> u64 {
    let (carrier, _) = name_carrier(reader, node_id, name_roles);
    names.name_of(carrier).map(loose_text_key).unwrap_or(NO_NAME_KEY)
}

/// subtree_nodes — Ce qu'elle fait (D169) : les composés et les calques d'un sous-arbre (le calque compris), par une pile de calques à
/// visiter (`members`), triés par id.
fn subtree_nodes<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Vec<NodeId> {
    let mut to_visit = vec![calque_node_id];
    let mut seen: FxHashSet<NodeId> = FxHashSet::default();
    seen.insert(calque_node_id);
    let mut found = vec![calque_node_id];
    while let Some(current_node_id) = to_visit.pop() {
        for member_node_id in calque::members(reader, current_node_id, None) {
            if !seen.insert(member_node_id) {
                continue;
            }
            let member_is_calque = calque::is_calque(reader, member_node_id);
            if member_is_calque || reader.is_compound(member_node_id) {
                found.push(member_node_id);
            }
            if member_is_calque {
                to_visit.push(member_node_id);
            }
        }
    }
    found.sort_unstable();
    found
}

/// nodes_with_loose_name — À quoi ça sert (D169) : les nœuds d'un sous-arbre dont le nom, réduit (`loose_text`), est celui du texte donné :
/// « les noms du fichier qui reprennent la constante d'une branche » en un appel (G4b).
/// Exemple : dans un fichier qui a `DEFAULT_VALUE = 1` et `def f(default_value)`, `nodes_with_loose_name("DefaultValue", [attribut:nom],
/// fichier)` rend l'occurrence de la constante et le paramètre.
/// Ce qu'elle fait : les composés et calques du sous-arbre (`subtree_nodes`), gardés si `loose_name_key` vaut la clé du texte ; triés par id.
pub fn nodes_with_loose_name<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, text: &str, name_roles: &[NodeId], within: NodeId) -> Vec<NodeId> {
    let key = loose_text_key(text);
    if key == NO_NAME_KEY {
        return Vec::new();
    }
    subtree_nodes(reader, within).into_iter().filter(|&node_id| loose_name_key(reader, names, node_id, name_roles) == key).collect()
}

/// named_in_order — À quoi ça sert (D169, G2 point 3) : la suite des noms d'un calque dans l'ordre du texte (`task → uuid` : les identifiants
/// d'une fonction, hors mots-clés), là où `parts_ordered` (D140) ne range que les parties d'un nœud.
/// Exemple : `named_in_order(f, [attribut:nom])` rend `[(f, f, 0), (lecture de x, x, 21)]` : le calque f lui-même (nommé, octet 0), puis
/// l'occurrence de `x`.
/// Ce qu'elle fait : les composés et calques du sous-arbre qui ont une étendue et un porteur de nom (un rôle de nom, ou leur propre nom pour un
/// calque) ; (nœud, porteur du nom, octet de début), triés par (fichier, début, fin décroissante, id).
pub fn named_in_order<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, calque_node_id: NodeId, name_roles: &[NodeId]) -> Vec<(NodeId, NodeId, u32)> {
    /// (fichier, début, fin décroissante, nœud) : l'ordre du texte, le plus englobant d'abord.
    type TextOrder = (NodeId, u32, Reverse<u32>, NodeId);
    let mut found: Vec<(TextOrder, NodeId)> = Vec::new();
    for node_id in subtree_nodes(reader, calque_node_id) {
        let Some((file_node_id, start, end)) = names.span_of(node_id) else { continue };
        let (carrier, from_role) = name_carrier(reader, node_id, name_roles);
        if !from_role && !calque::is_calque(reader, node_id) {
            continue;
        }
        if names.name_of(carrier).is_none() {
            continue;
        }
        found.push(((file_node_id, start, Reverse(end), node_id), carrier));
    }
    found.sort_unstable();
    found.into_iter().map(|((_, start, _, node_id), carrier)| (node_id, carrier, start)).collect()
}

// ═══════════════════════════════════ D170 : la couverture des tests en faits ═══════════════════════════════════

/// Le score d'un nœud par le spectre des tests (D170) : combien de tests rouges et verts l'exécutent, et le score d'Ochiai.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumScore {
    pub node: NodeId,
    pub failed: u32,
    pub passed: u32,
    pub ochiai: f32,
}

/// spectrum_scores — À quoi ça sert (D170) : « où chercher d'abord » (G7 cas 2, 14, 17 b, 19) en une lecture, quand la couverture est
/// écrite en faits : un lien compté `test →exécute→ nœud` (le compte : le nombre de passages) dans la base, ou dans la version de la tâche
/// (`version_accumulate`). Ochiai = rouges(n) / √(rouges au total × (rouges(n) + verts(n))).
/// Exemple : `test_a` (rouge) et `test_b` (vert) exécutent `g` ; seul `test_a` exécute `h` : `spectrum_scores([g, h], exécute, [test_a])`
/// rend `[(h, 1, 0, 1,0), (g, 1, 1, 0,707)]`.
/// Ce qu'elle fait : pour chaque nœud, les sources vivantes de (comptée, rôle) ; rouges = celles de `failing`, verts = les autres ; le score ;
/// trié par score décroissant puis id.
pub fn spectrum_scores<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], role_node_id: NodeId, failing: &[NodeId]) -> Vec<SpectrumScore> {
    let stats = reader.layout().families.stats;
    let failing: FxHashSet<NodeId> = failing.iter().copied().collect();
    let total_failed = failing.len() as f64;
    let mut scores: Vec<SpectrumScore> = node_ids
        .iter()
        .map(|&node_id| {
            let tests: Vec<NodeId> = reader.sources_of_family(node_id, stats, role_node_id).into_iter().filter(|&test_node_id| live_link(reader, test_node_id, stats, role_node_id, node_id)).collect();
            let failed = tests.iter().filter(|test_node_id| failing.contains(test_node_id)).count() as u32;
            let passed = tests.len() as u32 - failed;
            let denominator = (total_failed * (failed + passed) as f64).sqrt();
            let ochiai = if denominator > 0.0 { (failed as f64 / denominator) as f32 } else { 0.0 };
            SpectrumScore { node: node_id, failed, passed, ochiai }
        })
        .collect();
    scores.sort_by(|a, b| b.ochiai.total_cmp(&a.ochiai).then(a.node.cmp(&b.node)));
    scores
}

/// reachers — À quoi ça sert (D170, G8 r6) : les calques (fonctions, méthodes, fichiers) qui atteignent un nœud par un rôle de renvoi, à
/// `depth` crans : « quels tests atteignent cette fonction » sans la largeur d'abord en Python. `within` ne filtre que la SORTIE (un test
/// atteint `f` par un assistant hors des tests).
/// Exemple : `test_g` appelle `g`, `g` appelle `f` : `reachers(f, appelle, 3, Some(tests))` rend `[(test_g, 2)]` ; sans `within`, `[(g, 1),
/// (test_g, 2)]`.
/// Ce qu'elle fait : par crans, pour chaque nœud de la frontière, les composés qui l'ont à ce rôle et les sources vivantes d'un lien compté
/// de ce rôle (`callers_of`) ; chaque source remonte à son calque (elle-même si c'est un calque) ; un calque neuf entre au cran suivant ;
/// triés par (cran, id).
pub fn reachers<R: Read + ?Sized>(reader: &R, target_node_id: NodeId, role_node_id: NodeId, depth: usize, within: Option<NodeId>) -> Vec<(NodeId, u32)> {
    let mut seen: FxHashSet<NodeId> = FxHashSet::default();
    seen.insert(target_node_id);
    let mut frontier = vec![target_node_id];
    let mut reached: Vec<(NodeId, u32)> = Vec::new();
    for crank in 1..=depth as u32 {
        let mut next = Vec::new();
        for &node_id in &frontier {
            for (source_node_id, calque_node_id) in callers_of(reader, node_id, role_node_id) {
                let enclosing = if calque::is_calque(reader, source_node_id) { Some(source_node_id) } else { calque_node_id };
                if let Some(enclosing_node_id) = enclosing
                    && seen.insert(enclosing_node_id)
                {
                    reached.push((enclosing_node_id, crank));
                    next.push(enclosing_node_id);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    if let Some(within_node_id) = within {
        let mut subtree = Subtree::new(reader, within_node_id);
        reached.retain(|&(node_id, _)| subtree.contains(reader, node_id));
    }
    reached.sort_unstable_by_key(|&(node_id, crank)| (crank, node_id));
    reached
}

// ═══════════════════════════════════ D171 : la clé des écritures d'une version ═══════════════════════════════════

/// Une arête écrite par une version : (famille, source, rôle, cible).
type WrittenEdge = (u8, NodeId, NodeId, NodeId);
/// Ce qu'une version a fait d'une arête : les comptes ajoutés, la valeur posée.
type EdgeWrites = (Count, Option<Count>);

/// WriteKey — ce qu'une version a écrit, réduit à ce qui ne dépend pas de l'ordre des ids neufs ni du moment des `commit_version` (D171) :
/// les arêtes (ajouts sommés, dernière valeur posée), les remplacements, les textes, les noms. Construit par `version_write_key`.
#[derive(Default)]
pub struct WriteKey {
    edges: FxHashMap<WrittenEdge, EdgeWrites>,
    replaced: Vec<(NodeId, NodeId)>,
    texts: Vec<(NodeId, u64)>,
    names: Vec<(NodeId, u64, NodeId, bool)>,
}

impl WriteKey {
    /// layer — Ce qu'elle fait : la règle du pli (`Fold::fold_out`) : dans une étape, la valeur d'une arête est sa valeur posée (`sets`) plus
    /// ses ajouts (`adds`) ; d'une étape à la suivante (de la plus ancienne à l'ouvert), une valeur posée efface ce qui précède, des ajouts
    /// s'additionnent. Chaque arête sortante, par (famille, source, rôle, cible).
    pub fn layer(&mut self, layer: &Layer) {
        let mut step: FxHashMap<WrittenEdge, EdgeWrites> = FxHashMap::default();
        for node_id in layer.adds.ids() {
            if let Some(adjacency) = layer.adds.out(node_id) {
                for (key, edge) in adjacency.iter() {
                    step.entry((key.family(), node_id, key.role(), key.node)).or_insert((0, None)).0 += edge.count;
                }
            }
        }
        for node_id in layer.sets.ids() {
            if let Some(adjacency) = layer.sets.out(node_id) {
                for (key, edge) in adjacency.iter() {
                    step.entry((key.family(), node_id, key.role(), key.node)).or_insert((0, None)).1 = Some(edge.count);
                }
            }
        }
        for (edge, (added, set)) in step {
            let entry = self.edges.entry(edge).or_insert((0, None));
            match set {
                Some(value) => *entry = (added, Some(value)),
                None => entry.0 += added,
            }
        }
    }
    pub fn replaced(&mut self, old_node_id: NodeId, new_node_id: NodeId) {
        self.replaced.push((old_node_id, new_node_id));
    }
    pub fn text(&mut self, node_id: NodeId, text: &str) {
        self.texts.push((node_id, text_key(text)));
    }
    pub fn name(&mut self, scope_node_id: NodeId, text: &str, node_id: NodeId, add: bool) {
        self.names.push((scope_node_id, text_key(text), node_id, add));
    }

    /// finish — À quoi ça sert (D171) : la clé, et le nombre d'écritures retenues (0 : la version n'a rien écrit).
    /// Ce qu'elle fait : la cible d'une partie `octet` (l'octet de naissance d'une occurrence neuve, D74 : une notion propre à chaque essai) est
    /// effacée — elle dit OÙ, pas QUOI, comme dans la forme (D138) ; les ids NEUFS (`is_fresh`) de toutes les écritures, triés, remplacés par
    /// leur rang (bit 63 levé) —
    /// deux essais qui écrivent la même chose ont des ids neufs différents mais créés dans le même ordre ; chaque liste normalisée triée ;
    /// l'empreinte de tout.
    pub fn finish(self, is_fresh: impl Fn(NodeId) -> bool) -> (u64, usize) {
        let mut fresh: Vec<NodeId> = Vec::new();
        let mut note = |node_id: NodeId| {
            if node_id != 0 && is_fresh(node_id) {
                fresh.push(node_id);
            }
        };
        for &(_, source, role, target) in self.edges.keys() {
            note(source);
            note(role);
            if role != OCTET {
                note(target);
            }
        }
        for &(old, new) in &self.replaced {
            note(old);
            note(new);
        }
        for &(node_id, _) in &self.texts {
            note(node_id);
        }
        for &(scope, _, node_id, _) in &self.names {
            note(scope);
            note(node_id);
        }
        fresh.sort_unstable();
        fresh.dedup();
        let normal = |node_id: NodeId| -> u64 {
            match fresh.binary_search(&node_id) {
                Ok(rank) => (1u64 << 63) | rank as u64,
                Err(_) => node_id as u64,
            }
        };
        let mut edges: Vec<(u8, u64, u64, u64, Count, Option<Count>)> = self.edges.iter().filter(|&(_, &(add, set))| add != 0 || set.is_some()).map(|(&(family, source, role, target), &(add, set))| (family, normal(source), normal(role), if role == OCTET { 0 } else { normal(target) }, add, set)).collect();
        edges.sort_unstable();
        let mut replaced: Vec<(u64, u64)> = self.replaced.iter().map(|&(old, new)| (normal(old), normal(new))).collect();
        replaced.sort_unstable();
        let mut texts: Vec<(u64, u64)> = self.texts.iter().map(|&(node_id, key)| (normal(node_id), key)).collect();
        texts.sort_unstable();
        let mut names: Vec<(u64, u64, u64, bool)> = self.names.iter().map(|&(scope, key, node_id, add)| (normal(scope), key, normal(node_id), add)).collect();
        names.sort_unstable();
        let mut hasher = StableHasher::new();
        hasher.bytes(b"writes");
        hasher.u64(edges.len() as u64);
        for (family, source, role, target, add, set) in &edges {
            hasher.u64(*family as u64);
            hasher.u64(*source);
            hasher.u64(*role);
            hasher.u64(*target);
            hasher.u64(*add as u64);
            hasher.u64(set.map(|value| value as u64 + 1).unwrap_or(0));
        }
        hasher.u64(replaced.len() as u64);
        for (old, new) in &replaced {
            hasher.u64(*old);
            hasher.u64(*new);
        }
        hasher.u64(texts.len() as u64);
        for (node_id, key) in &texts {
            hasher.u64(*node_id);
            hasher.u64(*key);
        }
        hasher.u64(names.len() as u64);
        for (scope, key, node_id, add) in &names {
            hasher.u64(*scope);
            hasher.u64(*key);
            hasher.u64(*node_id);
            hasher.u64(*add as u64);
        }
        let writes = edges.len() + replaced.len() + texts.len() + names.len();
        (hasher.finish(), writes)
    }
}

// ═══════════════════════════════════ D172 : les valeurs d'une relation ═══════════════════════════════════

/// Une règle d'événement de `relation_values` (D172) : la tête, les rôles où le sujet peut être, les rôles où se lit la valeur (la table
/// `RELATIONS_TAKALAYA` du banc d'ingestion de Cortex : `father` → `parent{enfant: S, pere: V}`).
#[derive(Clone, Debug, Default)]
pub struct EventRule {
    pub head: NodeId,
    pub subject_roles: Vec<NodeId>,
    pub object_roles: Vec<NodeId>,
}

/// Un fait d'une relation (D172) : la valeur, le sujet qui la porte, l'événement (0 : un lien de profil), le rôle, le compte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelationValue {
    pub value: NodeId,
    pub subject: NodeId,
    pub event: NodeId,
    pub role: NodeId,
    pub count: Count,
}

/// occurrences_any — Ce qu'elle fait : les composés vivants qui ont ce nœud en partie (structure, tout rôle hors tête, ancrage, octet), par
/// les tranches entrantes ; triés par id, les `limit` premiers.
fn occurrences_any<R: Read + ?Sized>(reader: &R, node_id: NodeId, limit: Option<usize>) -> Vec<NodeId> {
    let layout = reader.layout();
    let mut found: Vec<NodeId> = Vec::new();
    for (family, role_node_id, _) in reader.in_slices(node_id) {
        if family != layout.families.structure || role_node_id == layout.kind || role_node_id == DANS || role_node_id == OCTET {
            continue;
        }
        found.extend(reader.sources_of_family(node_id, family, role_node_id));
    }
    found.sort_unstable();
    found.dedup();
    found.retain(|&compound_node_id| reader.compound_count(compound_node_id).unwrap_or(0) > 0);
    if let Some(limit) = limit {
        found.truncate(limit);
    }
    found
}

/// role_matches — Ce qu'elle fait : vrai si le rôle est dans la liste, lui ou son rôle général (`rang→`).
fn role_matches<R: Read + ?Sized>(reader: &R, role_node_id: NodeId, roles: &[NodeId]) -> bool {
    roles.contains(&role_node_id) || reader.first_link_of_family(role_node_id, reader.layout().families.nature, RANG).is_some_and(|general| roles.contains(&general))
}

/// relation_values — À quoi ça sert (D172) : « les valeurs de cette relation pour ces sujets, avec leurs comptes » en un appel (G5 : rejoué
/// en Python depuis le banc, `faits_du_role`) : les liens de profil des rôles donnés et les événements dont le sujet tient un rôle sujet ;
/// la provenance de chaque événement est ajoutée par la façade.
/// Exemple (2Wiki) : sujets = [cleopatra iv], liens = [], événements = [parent{enfant → pere}] rend `[(antiochus ix cyzicenus, cleopatra iv,
/// parent{…}, pere, 1)]`.
/// Ce qu'elle fait : pour chaque sujet qui n'est pas un composé : (1) chaque lien compté positif d'un rôle de `link_roles` ; (2) les composés
/// vivants qui l'ont en partie (`occurrences_any`, les `limit` premiers par id, comme `OCCURRENCES_MAX` du banc), dont la tête est celle d'une
/// règle et dont une partie d'un rôle sujet est lui : chaque autre partie d'un rôle objet, avec le compte du composé.
pub fn relation_values<R: Read + ?Sized>(reader: &R, subjects: &[NodeId], link_roles: &[NodeId], events: &[EventRule], limit: Option<usize>) -> Vec<RelationValue> {
    let stats = reader.layout().families.stats;
    let mut values: Vec<RelationValue> = Vec::new();
    for &subject_node_id in subjects {
        if reader.is_compound(subject_node_id) {
            continue;
        }
        for &role_node_id in link_roles {
            for (value_node_id, count) in reader.links_of_family(subject_node_id, stats, role_node_id) {
                if count > 0 {
                    values.push(RelationValue { value: value_node_id, subject: subject_node_id, event: 0, role: role_node_id, count });
                }
            }
        }
        if events.is_empty() {
            continue;
        }
        for event_node_id in occurrences_any(reader, subject_node_id, limit) {
            let Some(head_node_id) = reader.head(event_node_id) else { continue };
            let count = reader.compound_count(event_node_id).unwrap_or(0);
            let parts = reader.parts(event_node_id);
            for rule in events.iter().filter(|rule| rule.head == head_node_id) {
                if !parts.iter().any(|&(role_node_id, part_node_id)| part_node_id == subject_node_id && role_matches(reader, role_node_id, &rule.subject_roles)) {
                    continue;
                }
                for &(role_node_id, part_node_id) in &parts {
                    if part_node_id != subject_node_id && role_matches(reader, role_node_id, &rule.object_roles) {
                        values.push(RelationValue { value: part_node_id, subject: subject_node_id, event: event_node_id, role: role_node_id, count });
                    }
                }
            }
        }
    }
    values
}

// ═══════════════════════════════════ D173 : les valeurs rattachées par un fait ═══════════════════════════════════

/// attached_values — À quoi ça sert (D173) : depuis un ensemble de nœuds déjà dits, les nœuds reliés par UN fait (G6 cas 8 « cohérent » :
/// une valeur n'est admise en tête que si un fait la rattache à ce qui est déjà écrit ; `valeurs_atteignables` le faisait en Python) :
/// par un lien compté (dans les deux sens), ou comme autre partie d'un événement qui a le nœud en partie.
/// Exemple : `attached_values([tebrau river])` rend `(tebrau river, country, malaysia, 2)` (un lien) et `(tebrau river, e, johor, 1)` pour
/// `e = flow{agent: tebrau river, dans: johor}` — `via` est le rôle d'un lien, ou l'id de l'événement.
/// Ce qu'elle fait : pour chaque nœud : (1) ses liens comptés positifs (sauf vers un type du schéma), d'un rôle de `roles` s'il est donné ;
/// (2) les sources vivantes d'un lien compté vers lui (compte relu sur la source) ; (3) les composés vivants qui l'ont en partie
/// (`occurrences_any`, `limit`), leurs autres parties hors rôles réservés ; (depuis, via, vers, compte), sans doublon, dans l'ordre de lecture.
pub fn attached_values<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], roles: Option<&[NodeId]>, limit: Option<usize>) -> Vec<(NodeId, NodeId, NodeId, Count)> {
    let stats = reader.layout().families.stats;
    let wanted = |role_node_id: NodeId| roles.is_none_or(|roles| role_matches(reader, role_node_id, roles));
    let mut seen: FxHashSet<(NodeId, NodeId, NodeId)> = FxHashSet::default();
    let mut found: Vec<(NodeId, NodeId, NodeId, Count)> = Vec::new();
    let mut push = |found: &mut Vec<(NodeId, NodeId, NodeId, Count)>, row: (NodeId, NodeId, NodeId, Count)| {
        if seen.insert((row.0, row.1, row.2)) {
            found.push(row);
        }
    };
    for &node_id in node_ids {
        for (family, role_node_id, target_node_id, count) in reader.edges_out(node_id) {
            if family == stats && count > 0 && !is_reserved_role(role_node_id) && wanted(role_node_id) && !calque::is_schema_type(reader, target_node_id) {
                push(&mut found, (node_id, role_node_id, target_node_id, count));
            }
        }
        for (family, role_node_id, _) in reader.in_slices(node_id) {
            if family != stats || is_reserved_role(role_node_id) || !wanted(role_node_id) {
                continue;
            }
            for source_node_id in reader.sources_of_family(node_id, stats, role_node_id) {
                let count = reader.links_of_family(source_node_id, stats, role_node_id).into_iter().find(|&(target_node_id, _)| target_node_id == node_id).map(|(_, count)| count).unwrap_or(0);
                if count > 0 {
                    push(&mut found, (node_id, role_node_id, source_node_id, count));
                }
            }
        }
        for event_node_id in occurrences_any(reader, node_id, limit) {
            let count = reader.compound_count(event_node_id).unwrap_or(0);
            for (role_node_id, part_node_id) in reader.parts(event_node_id) {
                if part_node_id != node_id && !is_reserved_role(role_node_id) && wanted(role_node_id) {
                    push(&mut found, (node_id, event_node_id, part_node_id, count));
                }
            }
        }
    }
    found
}

// ═══════════════════════════════════ D174 : le parent de place, par lots, sur tout lecteur ═══════════════════════════════════

/// structure_parent_of — À quoi ça sert (D174) : `structure_parent` (D110, D135) sur n'importe quel lecteur (l'archive mappée, son pli de
/// version), pour un lot : la place d'un calque dans le corps (`corps#2` du fichier, `corps#1` d'un `si`) que `node_lines` ne donne pas (son
/// parent y est le calque par `dans`, C0 point 2), le parent structurel en lot (G8 r12).
/// Exemple : la lecture de `x` dans `f` rend `(f, corps#1)` ; l'argument d'un appel `(appel, argument#1)` ; une notion, rien.
/// Ce qu'elle fait : la règle de `Takalaya::structure_parent_with`, la table entrante lue par `edges_in_visit` : (a) un composé vivant qui l'a en
/// partie par un rôle qui n'est ni la tête, ni `dans`, ni `octet` ; (b) un calque qui le vise par un lien compté positif et qui est son calque,
/// ou par un rôle de STRUCTURE (`schema::is_part_role` du rôle général) ; un seul candidat : lui ; plusieurs : le plus intérieur dont
/// l'étendue l'englobe.
pub fn structure_parent_of<R: Read + ?Sized>(reader: &R, node_id: NodeId, span_of: &dyn Fn(NodeId) -> Option<(NodeId, u32, u32)>) -> Option<(NodeId, NodeId)> {
    if !reader.is_compound(node_id) && !calque::is_calque(reader, node_id) {
        return None;
    }
    let layout = reader.layout();
    let (structure_family, stats_family) = (layout.families.structure, layout.families.stats);
    let mut calque_of_node: Option<Option<NodeId>> = None;
    let mut candidates: Vec<(NodeId, NodeId)> = Vec::new();
    let mut entries: Vec<(u8, NodeId, NodeId, Count)> = Vec::new();
    reader.edges_in_visit(node_id, &mut |family, role_node_id, source_node_id, count| {
        if family == structure_family || family == stats_family {
            entries.push((family, role_node_id, source_node_id, count));
        }
        true
    });
    for (family, role_node_id, source_node_id, count) in entries {
        if family == structure_family {
            if [layout.kind, DANS, OCTET].contains(&role_node_id) || reader.compound_count(source_node_id).unwrap_or(0) == 0 {
                continue;
            }
            candidates.push((source_node_id, role_node_id));
        } else if count > 0 && calque::is_calque(reader, source_node_id) {
            let calque_node_id = *calque_of_node.get_or_insert_with(|| calque::parent(reader, node_id));
            if calque_node_id == Some(source_node_id) || crate::schema::is_part_role(reader, calque::general_role(reader, role_node_id)) {
                candidates.push((source_node_id, role_node_id));
            }
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    if candidates.len() <= 1 {
        return candidates.first().copied();
    }
    let (file_node_id, start, end) = span_of(node_id)?;
    candidates
        .into_iter()
        .filter_map(|(parent_node_id, role_node_id)| {
            let (parent_file_node_id, parent_start, parent_end) = span_of(parent_node_id)?;
            (parent_file_node_id == file_node_id && parent_start <= start && parent_end >= end).then_some(((Reverse(parent_start), parent_end, parent_node_id), role_node_id))
        })
        .min()
        .map(|((_, _, parent_node_id), role_node_id)| (parent_node_id, role_node_id))
}

// ═══════════════════════════════════ les façades : la base chargée et ses versions ═══════════════════════════════════

impl crate::Takalaya {
    /// source_of — Ce qu'elle fait (D161) : `tutors::node_source` sur la base (le texte d'un fichier, ou la tranche d'octets de l'étendue).
    pub fn source_of(&self, node_id: NodeId) -> Option<String> {
        node_source(node_id, self.memory.span(node_id), |file_node_id| self.memory.source(file_node_id))
    }

    /// find_in — À quoi ça sert (D163) : `find` d'un composé rangé dans un calque (`compound_in`, `event_in`) : sa partie d'ancrage `dans`
    /// fait partie de son squelette, `find(tête, parties)` sans elle ne le trouve pas (C0). Exemple : après `compound_in(K, contexte, [(sorte,
    /// a), (avant, strip)], 1)`, `find_in(K, contexte, [(sorte, a), (avant, strip)])` le rend ; `find(contexte, …)` rend rien.
    /// Ce qu'elle fait : `find(tête, parties + (dans, calque))`. Une occurrence (`occurrence_in`) a aussi une partie `octet` : elle se trouve
    /// par `nodes_at` (D144), pas par `find_in`.
    pub fn find_in(&self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
        let mut anchored = parts.to_vec();
        anchored.push((DANS, calque_node_id));
        self.find(head_node_id, &anchored)
    }

    /// links_top — Ce qu'elle fait (D164) : `tutors::links_top` sur la base.
    pub fn links_top(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, k: Option<usize>) -> Vec<(NodeId, Count)> {
        links_top(&self.memory, source_node_id, family, role_node_id, k)
    }

    /// version_links_top — Ce qu'elle fait (D164) : `tutors::links_top` à travers une version.
    pub fn version_links_top(&self, version_id: crate::version::VersionId, source_node_id: NodeId, family: u8, role_node_id: NodeId, k: Option<usize>) -> Result<Vec<(NodeId, Count)>, crate::TakalayaError> {
        Ok(links_top(&self.version_reader(version_id)?, source_node_id, family, role_node_id, k))
    }

    /// name_uses — Ce qu'elle fait (D165) : `tutors::name_uses` sur la base (les lignes lues dans les sources).
    pub fn name_uses(&self, symbols: &[NodeId], query: &UsesQuery) -> Vec<NameUse> {
        name_uses(&self.memory, self, |file_node_id| self.memory.source(file_node_id), symbols, query)
    }

    /// version_name_uses — Ce qu'elle fait (D165) : à travers une version : ses occurrences neuves comptent (sans étendue : ligne 0), ses
    /// composés retirés non.
    pub fn version_name_uses(&self, version_id: crate::version::VersionId, symbols: &[NodeId], query: &UsesQuery) -> Result<Vec<NameUse>, crate::TakalayaError> {
        let names = self.version_name_reader(version_id)?;
        Ok(name_uses(&self.version_reader(version_id)?, &names, |file_node_id| self.memory.source(file_node_id), symbols, query))
    }

    /// unread_names — Ce qu'elle fait (D166) : la portée propre du calque (`visible_names`, premier étage), puis `tutors::unread_symbols`.
    pub fn unread_names(&self, calque_node_id: NodeId, query: &UsesQuery, read_contexts: &[NodeId]) -> Vec<(String, NodeId, usize)> {
        let scope = own_scope(self.visible_names(calque_node_id, query.excluded), calque_node_id);
        unread_symbols(&self.memory, self, |file_node_id| self.memory.source(file_node_id), &scope, query, read_contexts)
    }

    /// version_unread_names — Ce qu'elle fait (D166) : la portée vue par la version (`version_visible_names`), les usages à travers elle.
    pub fn version_unread_names(&self, version_id: crate::version::VersionId, calque_node_id: NodeId, query: &UsesQuery, read_contexts: &[NodeId]) -> Result<Vec<(String, NodeId, usize)>, crate::TakalayaError> {
        let scope = own_scope(self.version_visible_names(version_id, calque_node_id, query.excluded)?, calque_node_id);
        let names = self.version_name_reader(version_id)?;
        Ok(unread_symbols(&self.version_reader(version_id)?, &names, |file_node_id| self.memory.source(file_node_id), &scope, query, read_contexts))
    }

    /// form_place_values_where — Ce qu'elle fait (D167) : `tutors::form_place_values_where` sur la base.
    #[allow(clippy::too_many_arguments)]
    pub fn form_place_values_where(&self, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>, query: &PlaceQuery) -> (Vec<(NodeId, Count)>, usize) {
        form_place_values_where(&self.memory, self, index, key, place, fixed_roles, k, sample, query)
    }

    /// sequence_form_key — Ce qu'elle fait (D168) : `tutors::sequence_form_key` sur la base.
    pub fn sequence_form_key(&self, node_ids: &[NodeId], fixed_roles: &[NodeId]) -> u64 {
        sequence_form_key(&self.memory, self, node_ids, fixed_roles)
    }

    /// body_window_keys — Ce qu'elle fait (D168) : `tutors::body_window_keys` sur la base.
    pub fn body_window_keys(&self, parent_node_id: NodeId, body_role_node_id: NodeId, width: usize, fixed_roles: &[NodeId]) -> (Vec<NodeId>, Vec<u64>) {
        body_window_keys(&self.memory, self, parent_node_id, body_role_node_id, width, fixed_roles)
    }

    /// loose_name_keys — Ce qu'elle fait (D169) : `tutors::loose_name_key` pour chaque nœud.
    pub fn loose_name_keys(&self, node_ids: &[NodeId], name_roles: &[NodeId]) -> Vec<u64> {
        node_ids.iter().map(|&node_id| loose_name_key(&self.memory, self, node_id, name_roles)).collect()
    }

    /// nodes_with_loose_name — Ce qu'elle fait (D169) : `tutors::nodes_with_loose_name` sur la base.
    pub fn nodes_with_loose_name(&self, text: &str, name_roles: &[NodeId], within: NodeId) -> Vec<NodeId> {
        nodes_with_loose_name(&self.memory, self, text, name_roles, within)
    }

    /// named_in_order — Ce qu'elle fait (D169) : `tutors::named_in_order` sur la base.
    pub fn named_in_order(&self, calque_node_id: NodeId, name_roles: &[NodeId]) -> Vec<(NodeId, NodeId, u32)> {
        named_in_order(&self.memory, self, calque_node_id, name_roles)
    }

    /// spectrum_scores — Ce qu'elle fait (D170) : `tutors::spectrum_scores` sur la base.
    pub fn spectrum_scores(&self, node_ids: &[NodeId], role_node_id: NodeId, failing: &[NodeId]) -> Vec<SpectrumScore> {
        spectrum_scores(&self.memory, node_ids, role_node_id, failing)
    }

    /// version_spectrum_scores — Ce qu'elle fait (D170) : à travers une version (la couverture écrite par la tâche, `version_accumulate`).
    pub fn version_spectrum_scores(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], role_node_id: NodeId, failing: &[NodeId]) -> Result<Vec<SpectrumScore>, crate::TakalayaError> {
        Ok(spectrum_scores(&self.version_reader(version_id)?, node_ids, role_node_id, failing))
    }

    /// reachers — Ce qu'elle fait (D170) : `tutors::reachers` sur la base.
    pub fn reachers(&self, target_node_id: NodeId, role_node_id: NodeId, depth: usize, within: Option<NodeId>) -> Vec<(NodeId, u32)> {
        reachers(&self.memory, target_node_id, role_node_id, depth, within)
    }

    /// relation_values — Ce qu'elle fait (D172) : `tutors::relation_values` sur la base, chaque fait avec la provenance de son événement.
    pub fn relation_values(&self, subjects: &[NodeId], link_roles: &[NodeId], events: &[EventRule], limit: Option<usize>) -> Vec<(RelationValue, Vec<NodeId>)> {
        relation_values(&self.memory, subjects, link_roles, events, limit)
            .into_iter()
            .map(|value| {
                let provenance = if value.event == 0 { Vec::new() } else { self.provenance(value.event).to_vec() };
                (value, provenance)
            })
            .collect()
    }

    /// attached_values — Ce qu'elle fait (D173) : `tutors::attached_values` sur la base.
    pub fn attached_values(&self, node_ids: &[NodeId], roles: Option<&[NodeId]>, limit: Option<usize>) -> Vec<(NodeId, NodeId, NodeId, Count)> {
        attached_values(&self.memory, node_ids, roles, limit)
    }

    /// structure_parents — Ce qu'elle fait (D174) : `structure_parent` (D110) pour un lot de nœuds de la base.
    pub fn structure_parents(&self, node_ids: &[NodeId]) -> Vec<Option<(NodeId, NodeId)>> {
        node_ids.iter().map(|&node_id| self.structure_parent(node_id)).collect()
    }
}

// ═══════════════════════════════════ l'archive mappée ═══════════════════════════════════

impl crate::archive::ArchivedView {
    /// source_of — Ce qu'elle fait (D161) : `tutors::node_source` sur le fichier mappé.
    pub fn source_of(&self, node_id: NodeId) -> Option<String> {
        node_source(node_id, self.span(node_id), |file_node_id| self.source(file_node_id))
    }

    /// find_in — Ce qu'elle fait (D163) : `find(tête, parties + (dans, calque))` sur l'archive.
    pub fn find_in(&self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
        let mut anchored = parts.to_vec();
        anchored.push((DANS, calque_node_id));
        self.find(head_node_id, &anchored)
    }

    /// links_top — Ce qu'elle fait (D164) : `tutors::links_top` sur l'archive.
    pub fn links_top(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, k: Option<usize>) -> Vec<(NodeId, Count)> {
        links_top(self, source_node_id, family, role_node_id, k)
    }

    /// name_uses — Ce qu'elle fait (D165) : `tutors::name_uses` sur l'archive.
    pub fn name_uses(&self, symbols: &[NodeId], query: &UsesQuery) -> Vec<NameUse> {
        name_uses(self, self, |file_node_id| self.source(file_node_id), symbols, query)
    }

    /// unread_names — Ce qu'elle fait (D166) : la portée propre du calque, puis `tutors::unread_symbols` sur l'archive.
    pub fn unread_names(&self, calque_node_id: NodeId, query: &UsesQuery, read_contexts: &[NodeId]) -> Vec<(String, NodeId, usize)> {
        let scope = own_scope(self.visible_names(calque_node_id, query.excluded), calque_node_id);
        unread_symbols(self, self, |file_node_id| self.source(file_node_id), &scope, query, read_contexts)
    }

    /// form_place_values_where — Ce qu'elle fait (D167) : `tutors::form_place_values_where` sur l'archive.
    #[allow(clippy::too_many_arguments)]
    pub fn form_place_values_where(&self, index: &FormIndex, key: u64, place: usize, fixed_roles: &[NodeId], k: Option<usize>, sample: Option<usize>, query: &PlaceQuery) -> (Vec<(NodeId, Count)>, usize) {
        form_place_values_where(self, self, index, key, place, fixed_roles, k, sample, query)
    }

    /// sequence_form_key — Ce qu'elle fait (D168) : sur l'archive.
    pub fn sequence_form_key(&self, node_ids: &[NodeId], fixed_roles: &[NodeId]) -> u64 {
        sequence_form_key(self, self, node_ids, fixed_roles)
    }

    /// body_window_keys — Ce qu'elle fait (D168) : sur l'archive.
    pub fn body_window_keys(&self, parent_node_id: NodeId, body_role_node_id: NodeId, width: usize, fixed_roles: &[NodeId]) -> (Vec<NodeId>, Vec<u64>) {
        body_window_keys(self, self, parent_node_id, body_role_node_id, width, fixed_roles)
    }

    /// loose_name_keys — Ce qu'elle fait (D169) : sur l'archive.
    pub fn loose_name_keys(&self, node_ids: &[NodeId], name_roles: &[NodeId]) -> Vec<u64> {
        node_ids.iter().map(|&node_id| loose_name_key(self, self, node_id, name_roles)).collect()
    }

    /// nodes_with_loose_name — Ce qu'elle fait (D169) : sur l'archive.
    pub fn nodes_with_loose_name(&self, text: &str, name_roles: &[NodeId], within: NodeId) -> Vec<NodeId> {
        nodes_with_loose_name(self, self, text, name_roles, within)
    }

    /// named_in_order — Ce qu'elle fait (D169) : sur l'archive.
    pub fn named_in_order(&self, calque_node_id: NodeId, name_roles: &[NodeId]) -> Vec<(NodeId, NodeId, u32)> {
        named_in_order(self, self, calque_node_id, name_roles)
    }

    /// spectrum_scores — Ce qu'elle fait (D170) : sur l'archive.
    pub fn spectrum_scores(&self, node_ids: &[NodeId], role_node_id: NodeId, failing: &[NodeId]) -> Vec<SpectrumScore> {
        spectrum_scores(self, node_ids, role_node_id, failing)
    }

    /// reachers — Ce qu'elle fait (D170) : sur l'archive.
    pub fn reachers(&self, target_node_id: NodeId, role_node_id: NodeId, depth: usize, within: Option<NodeId>) -> Vec<(NodeId, u32)> {
        reachers(self, target_node_id, role_node_id, depth, within)
    }

    /// relation_values — Ce qu'elle fait (D172) : sur l'archive, avec la provenance de chaque événement.
    pub fn relation_values(&self, subjects: &[NodeId], link_roles: &[NodeId], events: &[EventRule], limit: Option<usize>) -> Vec<(RelationValue, Vec<NodeId>)> {
        relation_values(self, subjects, link_roles, events, limit)
            .into_iter()
            .map(|value| {
                let provenance = if value.event == 0 { Vec::new() } else { self.provenance(value.event) };
                (value, provenance)
            })
            .collect()
    }

    /// attached_values — Ce qu'elle fait (D173) : sur l'archive.
    pub fn attached_values(&self, node_ids: &[NodeId], roles: Option<&[NodeId]>, limit: Option<usize>) -> Vec<(NodeId, NodeId, NodeId, Count)> {
        attached_values(self, node_ids, roles, limit)
    }

    /// structure_parents — Ce qu'elle fait (D174) : `tutors::structure_parent_of` pour un lot, les étendues lues dans le fichier mappé.
    pub fn structure_parents(&self, node_ids: &[NodeId]) -> Vec<Option<(NodeId, NodeId)>> {
        let span_of = |node_id: NodeId| self.span(node_id);
        node_ids.iter().map(|&node_id| structure_parent_of(self, node_id, &span_of)).collect()
    }
}

// ═══════════════════════════════════ plusieurs archives ═══════════════════════════════════

impl crate::archive::Archives {
    /// source_of — Ce qu'elle fait (D161) : le texte du nœud, lu dans sa base.
    pub fn source_of(&self, global_id: u64) -> Option<String> {
        let (_, view, local_id) = self.home(global_id)?;
        view.source_of(local_id)
    }
}

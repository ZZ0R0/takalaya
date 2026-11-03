//! Les lectures demandées par la base de connaissance de code de Cortex (1er novembre 2026, D138 à D141) : la FORME d'un composé
//! (son type et ses rôles à toute profondeur, sans ses feuilles de texte), l'index des formes d'une base, les MOTS d'un nom
//! (`getLogger` → get, logger, getlogger), l'ordre du TEXTE des parties d'un composé, et l'appartenance à un calque pour une liste
//! de nœuds. Tout est générique : une fonction lit la base chargée (`Memory`) ou l'archive (`ArchivedView`) par le trait `Read`, et
//! les noms par le trait `Names` ; la façade et l'archive appellent les mêmes fonctions, donc répondent pareil (T11.68 à T11.72).
//!
//! Pourquoi les noms et pas les ids : une clé de forme doit être la même dans deux bases (la stdlib et un dépôt) ; les ids des rôles
//! et des types diffèrent d'une base à l'autre (créés à l'ingestion, dans l'ordre rencontré). Une clé est donc l'empreinte des NOMS :
//! « appel{fonction: attribut{objet: nom{attribut:nom: □, attribut:contexte: □}, attribut:nom: □, attribut:contexte: □},
//! argument#1: nom{…}} » — chaque feuille (une notion, un nombre) remplacée par □, sauf les valeurs des rôles FIXÉS par l'appelant.
use crate::calque;
use crate::layer::Read;
use crate::reserved::{DANS, OCTET};
use crate::{NodeId, TakalayaError};
use rustc_hash::FxHashMap;
use std::path::Path;

/// Les noms et les étendues, que le trait `Read` ne porte pas : la façade (`Takalaya`) et l'archive (`ArchivedView`) les fournissent.
pub trait Names {
    /// name_of — Exemple : `name_of(appel)` rend `Some("appel")` ; un composé rend rien. Ce qu'elle fait : à fournir.
    fn name_of(&self, node_id: NodeId) -> Option<&str>;
    /// span_of — Exemple : `span_of(littéral)` rend `Some((dates, 13, 35))`. Ce qu'elle fait : à fournir.
    fn span_of(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)>;
    /// notion_of — À quoi ça sert (D151) : la notion qu'un texte nu désigne dans la langue des textes (`intern("main")`) : la clé qui
    /// apparie le calque `main` aux occurrences dont `attribut:nom` vise cette notion. Exemple : `notion_of("main")` rend `Some(#9406)` ; un
    /// texte jamais vu rend rien. Ce qu'elle fait, par défaut : rien ; la façade et l'archive lisent leur table.
    fn notion_of(&self, _text: &str) -> Option<NodeId> {
        None
    }
    /// scoped_nodes_of — À quoi ça sert (D151) : les nœuds qu'un texte nomme dans une portée (`denote_in_calque`) : la fonction `main`
    /// dans son fichier, la variable `x` dans sa fonction. Exemple : `scoped_nodes_of("main")` rend `[(fichier, main)]`, trié. Ce qu'elle
    /// fait, par défaut : rien.
    fn scoped_nodes_of(&self, _text: &str) -> Vec<(NodeId, NodeId)> {
        Vec::new()
    }
}

// ═══════════════════════════════════ l'empreinte stable (la même sur toute machine, à toute version) ═══════════════════════════════════

/// Une empreinte de 64 bits qui ne dépend que des octets qu'on lui donne : FNV-1a 64 bits, puis le mélange final de MurmurHash3
/// (`fmix64`), pour qu'une clé change du tout au tout quand un seul octet change. Écrite ici plutôt que prise d'une bibliothèque : une
/// clé de forme se sauve dans un fichier (`FormIndex::save`) et doit se relire telle quelle dans un an.
pub struct StableHasher(u64);

impl StableHasher {
    /// new — Ce qu'elle fait : le décalage de base de FNV-1a 64.
    pub fn new() -> StableHasher {
        StableHasher(0xcbf2_9ce4_8422_2325)
    }
    /// bytes — Exemple : `bytes(b"appel")`. Ce qu'elle fait : pour chaque octet, `h ^= octet ; h *= 0x100000001b3`.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    /// u64 — Ce qu'elle fait : les 8 octets de la valeur, petit-boutien.
    pub fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }
    /// str — Ce qu'elle fait : la longueur (pour que « ab » + « c » ≠ « a » + « bc »), puis les octets.
    pub fn str(&mut self, text: &str) {
        self.u64(text.len() as u64);
        self.bytes(text.as_bytes());
    }
    /// finish — Ce qu'elle fait : `fmix64` ; jamais 0 (0 est la marque « pas encore calculé » des mémos : un 0 devient 1).
    pub fn finish(self) -> u64 {
        let mut hash = self.0;
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        hash ^= hash >> 33;
        if hash == 0 { 1 } else { hash }
    }
}

impl Default for StableHasher {
    fn default() -> Self {
        StableHasher::new()
    }
}

/// La clé d'une feuille libre (une notion ou un nombre dont le rôle n'est pas fixé) : le □ de la forme.
pub const LEAF_KEY: u64 = 0x5f5f_5f5f_5f5f_5f5f;
/// Au-delà de cette profondeur, un enfant est pris pour une feuille (une archive abîmée pourrait boucler ; un arbre de code n'y arrive pas).
const DEPTH_GUARD: usize = 256;

// ═══════════════════════════════════ D140 : l'ordre du texte des parties ═══════════════════════════════════

/// parts_ordered — À quoi ça sert (D140) : les parties d'un composé dans l'ORDRE DU TEXTE, pas dans l'ordre des clés. `parts()` rend
/// la table de structure telle qu'elle est rangée : triée par (rôle, nœud) (D127, D128), donc une `affectation` rend `valeur` avant
/// `cible#1` quand le rôle `valeur` a été créé avant `cible` ; l'ordre d'écriture n'est gardé nulle part.
/// Exemple : `affectation{cible#1: nom (octets 84–90), valeur: appel (93–123), dans: log.py, octet: 84}` → `[(cible#1, nom),
/// (valeur, appel), (dans, log.py), (octet, 84)]`.
/// Ce qu'elle fait : les parties dont l'étendue est CONTENUE dans celle du composé (même fichier, début ≥ son début, fin ≤ sa fin),
/// triées par (début, fin, rôle, nœud) ; puis toutes les autres (l'ancrage `dans`, l'`octet`, les notions sans étendue, un calque
/// englobant) dans l'ordre des clés. Un composé sans étendue rend `parts()` tel quel.
pub fn parts_ordered<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
    let parts = reader.parts(compound_node_id);
    let Some((file_node_id, start, end)) = names.span_of(compound_node_id) else { return parts };
    /// (début, fin, rôle, nœud) : la clé de tri d'une partie dont l'étendue est dans celle du composé.
    type TextOrder = (u32, u32, NodeId, NodeId);
    let mut inside: Vec<(TextOrder, (NodeId, NodeId))> = Vec::new();
    let mut outside: Vec<(NodeId, NodeId)> = Vec::new();
    for (role_node_id, part_node_id) in parts {
        match names.span_of(part_node_id) {
            Some((part_file_node_id, part_start, part_end)) if part_file_node_id == file_node_id && part_start >= start && part_end <= end => {
                inside.push(((part_start, part_end, role_node_id, part_node_id), (role_node_id, part_node_id)));
            }
            _ => outside.push((role_node_id, part_node_id)),
        }
    }
    inside.sort_unstable_by_key(|(key, _)| *key);
    inside.into_iter().map(|(_, part)| part).chain(outside).collect()
}

// ═══════════════════════════════════ D138 : la forme d'un composé ═══════════════════════════════════

/// is_form_part — Ce qu'elle fait : vrai pour une partie qui compte dans la forme : tout rôle sauf l'ancrage `dans` et l'`octet` (D64,
/// D74 : ils disent OÙ est l'occurrence, pas ce qu'elle est).
fn is_form_part(role_node_id: NodeId) -> bool {
    role_node_id != DANS && role_node_id != OCTET
}

/// leaf_value_key — Ce qu'elle fait : la clé d'une feuille d'un rôle fixé : l'empreinte de son nom (ou de sa valeur numérique écrite en
/// décimal si elle n'a pas de nom) ; une feuille sans l'un ni l'autre, `LEAF_KEY`.
fn leaf_value_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_id: NodeId) -> u64 {
    let mut hasher = StableHasher::new();
    hasher.bytes(b"value");
    match names.name_of(node_id) {
        Some(name) => hasher.str(name),
        None => match reader.numeric(node_id) {
            Some(value) => hasher.str(&value.to_string()),
            None => return LEAF_KEY,
        },
    }
    hasher.finish()
}

/// calque_leaf_key — Ce qu'elle fait : la clé d'un calque pris en partie (un `lambda`, une compréhension) : l'empreinte de « calque » et du
/// nom de son type ; son contenu n'est pas lu (il est dans un autre calque, pas dans les parties).
pub(crate) fn calque_leaf_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, calque_node_id: NodeId) -> u64 {
    let mut hasher = StableHasher::new();
    hasher.bytes(b"calque");
    hasher.str(calque::type_of(reader, calque_node_id).and_then(|type_node_id| names.name_of(type_node_id)).unwrap_or(""));
    hasher.finish()
}

/// name_or_id — Ce qu'elle fait : le nom d'un rôle ou d'un type, ou `#id` s'il n'en a pas (un rôle a toujours un nom ; la garde évite une
/// panique sur une archive abîmée).
fn name_or_id<N: Names + ?Sized>(names: &N, node_id: NodeId) -> String {
    names.name_of(node_id).map(str::to_string).unwrap_or_else(|| format!("#{node_id}"))
}

/// form_key_memo — Ce qu'elle fait : la clé d'un nœud, avec un mémo (0 = pas encore calculé) indexé par id quand il est fourni ; une
/// feuille libre rend `LEAF_KEY`, une feuille d'un rôle fixé sa valeur, un calque son type, un composé l'empreinte de sa tête et de ses
/// (nom de rôle, clé de l'enfant) triés.
fn form_key_memo<R: Read + ?Sized, N: Names + ?Sized>(
    reader: &R,
    names: &N,
    node_id: NodeId,
    role_node_id: Option<NodeId>,
    fixed_roles: &[NodeId],
    memo: &mut Option<&mut Vec<u64>>,
    depth: usize,
) -> u64 {
    if depth > DEPTH_GUARD {
        return LEAF_KEY;
    }
    let Some(head_node_id) = reader.head(node_id) else {
        if calque::is_calque(reader, node_id) {
            return calque_leaf_key(reader, names, node_id);
        }
        return match role_node_id {
            Some(role_node_id) if fixed_roles.contains(&role_node_id) => leaf_value_key(reader, names, node_id),
            _ => LEAF_KEY,
        };
    };
    if let Some(memo) = memo.as_deref()
        && let Some(&known) = memo.get(node_id as usize)
        && known != 0
    {
        return known;
    }
    let mut children: Vec<(String, u64)> = reader
        .parts(node_id)
        .into_iter()
        .filter(|&(part_role_node_id, _)| is_form_part(part_role_node_id))
        .map(|(part_role_node_id, part_node_id)| {
            let child_key = form_key_memo(reader, names, part_node_id, Some(part_role_node_id), fixed_roles, memo, depth + 1);
            (name_or_id(names, part_role_node_id), child_key)
        })
        .collect();
    children.sort_unstable();
    let mut hasher = StableHasher::new();
    hasher.bytes(b"compound");
    hasher.str(&name_or_id(names, head_node_id));
    hasher.u64(children.len() as u64);
    for (role_name, child_key) in &children {
        hasher.str(role_name);
        hasher.u64(*child_key);
    }
    let key = hasher.finish();
    if let Some(memo) = memo.as_deref_mut()
        && let Some(slot) = memo.get_mut(node_id as usize)
    {
        *slot = key;
    }
    key
}

/// form_key — À quoi ça sert (D138) : la FORME d'un composé, en une clé de 64 bits : son type, ses rôles (rangs compris) et la forme de
/// chacune de ses parties, à toute profondeur, sans ses feuilles de texte. Deux composés de même clé ne diffèrent que par leurs
/// feuilles : `logging.getLogger(name)` et `os.path.join(a)` ont la même clé (appel d'un attribut d'un nom, un argument qui est un nom).
/// `fixed_roles` : les rôles dont la VALEUR fait partie de la forme (`attribut:contexte` : une lecture et une écriture de `x` sont deux
/// formes ; `attribut:sorte` d'un littéral) ; les autres feuilles sont des □. La clé est l'empreinte des NOMS (types, rôles, valeurs
/// fixées), donc la même d'une base à l'autre (D60 : les ids diffèrent, pas les noms).
/// Exemple : `form_key(appel_getLogger, &[contexte])` = `form_key(appel_join, &[contexte])` ≠ `form_key(appel_getLogger, &[])` (la
/// valeur « lecture » n'entre plus dans la clé — les clés sans et avec rôles fixés ne se comparent pas entre elles).
/// Ce qu'elle fait : rien pour un nœud qui n'est pas un composé (une notion, un calque) ; sinon `form_key_memo` sans mémo.
pub fn form_key<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Option<u64> {
    if !reader.is_compound(compound_node_id) {
        return None;
    }
    Some(form_key_memo(reader, names, compound_node_id, None, fixed_roles, &mut None, 0))
}

/// form_leaves — À quoi ça sert (D138) : les feuilles LIBRES d'un composé, dans l'ordre du texte : ce qui, à forme égale, distingue deux
/// composés (le vecteur que Cortex compare : « à au plus 2 feuilles près »).
/// Exemple : `form_leaves(appel « logging.getLogger(name) », &[contexte])` rend `[logging, getLogger, name]` (les notions des
/// `attribut:nom`, dans l'ordre des octets) ; sans rôle fixé : `[logging, lecture, getLogger, lecture, name, lecture]`.
/// Ce qu'elle fait : parcours en profondeur par `parts_ordered`, hors `dans` et `octet` et hors rôles fixés ; une notion ou un nombre est
/// une feuille ; un calque n'en donne aucune (son contenu n'est pas dans les parties) ; un nœud qui n'est pas un composé rend `[]`.
pub fn form_leaves<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Vec<NodeId> {
    let mut leaves = Vec::new();
    if reader.is_compound(compound_node_id) {
        collect_leaves(reader, names, compound_node_id, fixed_roles, &mut leaves, 0);
    }
    leaves
}

/// collect_leaves — Ce qu'elle fait : la récursion de `form_leaves`.
fn collect_leaves<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, node_id: NodeId, fixed_roles: &[NodeId], leaves: &mut Vec<NodeId>, depth: usize) {
    if depth > DEPTH_GUARD {
        return;
    }
    for (role_node_id, part_node_id) in parts_ordered(reader, names, node_id) {
        if !is_form_part(role_node_id) || fixed_roles.contains(&role_node_id) {
            continue;
        }
        if reader.is_compound(part_node_id) {
            collect_leaves(reader, names, part_node_id, fixed_roles, leaves, depth + 1);
        } else if !calque::is_calque(reader, part_node_id) {
            leaves.push(part_node_id);
        }
    }
}

// ═══════════════════════════════════ D138 : l'index des formes d'une base ═══════════════════════════════════

/// Les 8 octets qui ouvrent un fichier d'index des formes.
const FORM_INDEX_MAGIC: &[u8; 8] = b"TKFORM01";

/// L'index des formes d'une base : pour chaque composé sa clé, et pour chaque clé ses composés. Deux tableaux triés (déterministes :
/// deux constructions de la même base donnent les mêmes octets), relus par recherche dichotomique. Construit en mémoire
/// (`FormIndex::build`, ~1 s par million d'ids) ou relu d'un fichier à côté de la base (`save` / `open`, 24 octets par composé).
pub struct FormIndex {
    /// Les NOMS des rôles fixés à la construction (pas leurs ids : un fichier d'index se relit sans sa base).
    fixed_role_names: Vec<String>,
    /// (clé, composé), trié.
    by_key: Vec<(u64, NodeId)>,
    /// (composé, clé), trié par composé.
    by_node: Vec<(NodeId, u64)>,
}

impl FormIndex {
    /// build — À quoi ça sert : l'index de toute une base, en mémoire.
    /// Exemple : `FormIndex::build(&view, &view, view.allocated(), &[contexte])` sur `code-stdlib.rkyv` (1 004 502 ids) : 731 420
    /// composés indexés.
    /// Ce qu'elle fait : pour chaque id de 1 à `allocated` exclu, s'il est un composé, sa clé (`form_key_memo` avec un mémo indexé par
    /// id : chaque composé est calculé une fois, même pris en partie par d'autres) ; les deux tableaux, triés.
    pub fn build<R: Read + ?Sized, N: Names + ?Sized>(reader: &R, names: &N, allocated: u32, fixed_roles: &[NodeId]) -> FormIndex {
        let mut memo = vec![0u64; allocated as usize + 1];
        let mut by_node: Vec<(NodeId, u64)> = Vec::new();
        for node_id in 1..allocated {
            if !reader.is_compound(node_id) {
                continue;
            }
            let key = form_key_memo(reader, names, node_id, None, fixed_roles, &mut Some(&mut memo), 0);
            by_node.push((node_id, key));
        }
        let mut by_key: Vec<(u64, NodeId)> = by_node.iter().map(|&(node_id, key)| (key, node_id)).collect();
        by_key.sort_unstable();
        let mut fixed_role_names: Vec<String> = fixed_roles.iter().map(|&role_node_id| name_or_id(names, role_node_id)).collect();
        fixed_role_names.sort_unstable();
        FormIndex { fixed_role_names, by_key, by_node }
    }

    /// fixed_role_names — Exemple : `["attribut:contexte", "attribut:sorte"]`. Ce qu'elle fait : les noms, triés.
    pub fn fixed_role_names(&self) -> &[String] {
        &self.fixed_role_names
    }

    /// len — Exemple : 731 420 sur la stdlib. Ce qu'elle fait : le nombre de composés indexés.
    pub fn len(&self) -> usize {
        self.by_node.len()
    }

    /// is_empty — Ce qu'elle fait : `len() == 0`.
    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty()
    }

    /// key_of — Exemple : `key_of(appel)` rend la clé calculée à la construction ; une notion ou un id inconnu rend rien. Ce qu'elle
    /// fait : recherche dichotomique dans `by_node`.
    pub fn key_of(&self, compound_node_id: NodeId) -> Option<u64> {
        self.by_node.binary_search_by_key(&compound_node_id, |&(node_id, _)| node_id).ok().map(|index| self.by_node[index].1)
    }

    /// nodes_of_form — À quoi ça sert : tous les composés d'une forme : les candidats à la copie.
    /// Exemple : `nodes_of_form(key_of(appel_getLogger), Some(20))` rend jusqu'à 20 appels de même forme, par id croissant.
    /// Ce qu'elle fait : la plage de la clé dans `by_key` (deux recherches dichotomiques), tronquée à `limit`.
    pub fn nodes_of_form(&self, key: u64, limit: Option<usize>) -> Vec<NodeId> {
        let start = self.by_key.partition_point(|&(entry_key, _)| entry_key < key);
        let end = self.by_key.partition_point(|&(entry_key, _)| entry_key <= key);
        let range = &self.by_key[start..end];
        range.iter().take(limit.unwrap_or(range.len())).map(|&(_, node_id)| node_id).collect()
    }

    /// count_of_form — Exemple : 17 pour la forme de `logging.getLogger(x)` dans un dépôt. Ce qu'elle fait : la taille de la plage.
    pub fn count_of_form(&self, key: u64) -> usize {
        let start = self.by_key.partition_point(|&(entry_key, _)| entry_key < key);
        let end = self.by_key.partition_point(|&(entry_key, _)| entry_key <= key);
        end - start
    }

    /// save — À quoi ça sert : garder l'index à côté de la base, pour ne pas le recalculer à chaque processus.
    /// Exemple : `save("code-stdlib.rkyv.formes")` écrit 17,6 Mo pour 731 420 composés.
    /// Ce qu'elle fait : `TKFORM01`, le nombre de noms fixés puis chaque nom (longueur u32, octets), le nombre d'entrées (u64), `by_key`
    /// (clé u64, nœud u32), `by_node` (nœud u32, clé u64) ; tout en petit-boutien. Une erreur d'écriture rend `Io`.
    pub fn save(&self, path: &Path) -> Result<(), TakalayaError> {
        let mut bytes: Vec<u8> = Vec::with_capacity(32 + self.by_key.len() * 24);
        bytes.extend_from_slice(FORM_INDEX_MAGIC);
        bytes.extend_from_slice(&(self.fixed_role_names.len() as u32).to_le_bytes());
        for name in &self.fixed_role_names {
            bytes.extend_from_slice(&(name.len() as u32).to_le_bytes());
            bytes.extend_from_slice(name.as_bytes());
        }
        bytes.extend_from_slice(&(self.by_key.len() as u64).to_le_bytes());
        for &(key, node_id) in &self.by_key {
            bytes.extend_from_slice(&key.to_le_bytes());
            bytes.extend_from_slice(&node_id.to_le_bytes());
        }
        for &(node_id, key) in &self.by_node {
            bytes.extend_from_slice(&node_id.to_le_bytes());
            bytes.extend_from_slice(&key.to_le_bytes());
        }
        std::fs::write(path, bytes).map_err(|error| TakalayaError::Io(error.to_string()))
    }

    /// open — À quoi ça sert : relire un index sauvé, sans sa base.
    /// Exemple : `FormIndex::open("code-stdlib.rkyv.formes")` en ~10 ms ; un fichier absent rend `Io`, un fichier qui ne commence pas par
    /// `TKFORM01` ou tronqué rend `Corrupt`.
    /// Ce qu'elle fait : l'inverse de `save`, chaque lecture gardée par la longueur restante.
    pub fn open(path: &Path) -> Result<FormIndex, TakalayaError> {
        let bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let corrupt = || TakalayaError::Corrupt(format!("index des formes illisible : {}", path.display()));
        let mut cursor = Cursor { bytes: &bytes, position: 0 };
        if cursor.take(8).ok_or_else(corrupt)? != FORM_INDEX_MAGIC {
            return Err(corrupt());
        }
        let name_count = cursor.u32().ok_or_else(corrupt)?;
        let mut fixed_role_names = Vec::with_capacity(name_count as usize);
        for _ in 0..name_count {
            let length = cursor.u32().ok_or_else(corrupt)? as usize;
            let name = std::str::from_utf8(cursor.take(length).ok_or_else(corrupt)?).map_err(|_| corrupt())?;
            fixed_role_names.push(name.to_string());
        }
        let entry_count = cursor.u64().ok_or_else(corrupt)? as usize;
        if bytes.len() - cursor.position != entry_count * 24 {
            return Err(corrupt());
        }
        let mut by_key = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let key = cursor.u64().ok_or_else(corrupt)?;
            let node_id = cursor.u32().ok_or_else(corrupt)?;
            by_key.push((key, node_id));
        }
        let mut by_node = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let node_id = cursor.u32().ok_or_else(corrupt)?;
            let key = cursor.u64().ok_or_else(corrupt)?;
            by_node.push((node_id, key));
        }
        if !by_key.is_sorted() || !by_node.is_sorted_by_key(|&(node_id, _)| node_id) {
            return Err(corrupt());
        }
        Ok(FormIndex { fixed_role_names, by_key, by_node })
    }
}

/// Un curseur de lecture sur les octets d'un index sauvé : chaque lecture rend rien si les octets manquent.
struct Cursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Cursor<'_> {
    fn take(&mut self, length: usize) -> Option<&[u8]> {
        let slice = self.bytes.get(self.position..self.position.checked_add(length)?)?;
        self.position += length;
        Some(slice)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|slice| u32::from_le_bytes(slice.try_into().unwrap()))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|slice| u64::from_le_bytes(slice.try_into().unwrap()))
    }
}

// ═══════════════════════════════════ D139 : les mots d'un nom ═══════════════════════════════════

/// Les classes de caractère du découpage.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Upper,
    Lower,
    Digit,
    Other,
}

/// class_of — Ce qu'elle fait : majuscule, minuscule (toute lettre qui n'est pas une majuscule : « é » est une minuscule), chiffre, autre.
fn class_of(character: char) -> CharClass {
    if character.is_uppercase() {
        CharClass::Upper
    } else if character.is_alphabetic() {
        CharClass::Lower
    } else if character.is_numeric() {
        CharClass::Digit
    } else {
        CharClass::Other
    }
}

/// words_of — À quoi ça sert (D139) : les MOTS d'un nom, en minuscules, pour la recherche par mot : les morceaux en casse de chameau,
/// autour des `_`, des `.` et de tout caractère qui n'est ni une lettre ni un chiffre, les suites de chiffres, et le nom entier.
/// Exemple : « getLogger » → `["get", "logger", "getlogger"]` ; « setup_logging » → `["setup", "logging", "setup_logging"]` ;
/// « HTTPServer » → `["http", "server", "httpserver"]` ; « base64 » → `["base", "64", "base64"]` ; « logging.handlers » →
/// `["logging", "handlers", "logging.handlers"]` ; « __init__ » → `["init", "__init__"]` ; « » → `[]`.
/// Ce qu'elle fait : un morceau s'ouvre à chaque changement de classe (lettre / chiffre / autre), à une majuscule après une minuscule
/// (`getLogger`), et à une majuscule suivie d'une minuscule après une majuscule (`HTTPServer` : HTTP | Server) ; les « autres » sont
/// jetés ; chaque morceau est mis en minuscules ; sans doublon, dans l'ordre ; le nom entier en minuscules à la fin s'il n'y est pas.
pub fn words_of(label: &str) -> Vec<String> {
    let characters: Vec<char> = label.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let push_current = |current: &mut String, words: &mut Vec<String>| {
        if !current.is_empty() {
            let word = current.to_lowercase();
            if !words.contains(&word) {
                words.push(word);
            }
            current.clear();
        }
    };
    for (index, &character) in characters.iter().enumerate() {
        let class = class_of(character);
        if class == CharClass::Other {
            push_current(&mut current, &mut words);
            continue;
        }
        if let Some(&previous) = index.checked_sub(1).and_then(|previous_index| characters.get(previous_index)) {
            let previous_class = class_of(previous);
            let letter_to_digit = (previous_class == CharClass::Digit) != (class == CharClass::Digit);
            let lower_to_upper = previous_class == CharClass::Lower && class == CharClass::Upper;
            let upper_run_then_word = previous_class == CharClass::Upper
                && class == CharClass::Upper
                && characters.get(index + 1).is_some_and(|&next| class_of(next) == CharClass::Lower);
            if (letter_to_digit && previous_class != CharClass::Other) || lower_to_upper || upper_run_then_word {
                push_current(&mut current, &mut words);
            }
        }
        current.push(character);
    }
    push_current(&mut current, &mut words);
    if !label.is_empty() {
        let whole = label.to_lowercase();
        if !words.contains(&whole) {
            words.push(whole);
        }
    }
    words
}

/// L'index des mots d'une langue : mot (minuscules) → les numéros des étiquettes qui le contiennent, dans l'ordre des étiquettes.
pub struct WordIndex {
    by_word: FxHashMap<Box<str>, Vec<u32>>,
    /// Le nombre d'étiquettes indexées : la base vivante en ajoute (les étiquettes ne font que s'ajouter) ; l'index se refait au-delà.
    label_count: usize,
}

impl WordIndex {
    /// build — Exemple : sur `code-stdlib.rkyv` (263 553 étiquettes), 364 713 mots. Ce qu'elle fait : `words_of` sur chaque étiquette,
    /// dans l'ordre des numéros.
    pub fn build<'a>(labels: impl Iterator<Item = &'a str>) -> WordIndex {
        let mut by_word: FxHashMap<Box<str>, Vec<u32>> = FxHashMap::default();
        let mut label_count = 0;
        for (label_id, text) in labels.enumerate() {
            label_count += 1;
            for word in words_of(text) {
                by_word.entry(word.into_boxed_str()).or_default().push(label_id as u32);
            }
        }
        WordIndex { by_word, label_count }
    }

    /// label_count — Ce qu'elle fait : le nombre d'étiquettes vues à la construction.
    pub fn label_count(&self) -> usize {
        self.label_count
    }

    /// word_count — Ce qu'elle fait : le nombre de mots distincts.
    pub fn word_count(&self) -> usize {
        self.by_word.len()
    }

    /// labels_with — Exemple : `labels_with("logger")` rend les numéros des étiquettes « getLogger », « logger », « Logger »… ; un mot
    /// vide ou inconnu rend `[]`. Ce qu'elle fait : la clé en minuscules, sans blancs aux bords.
    pub fn labels_with(&self, word: &str) -> &[u32] {
        let word = word.trim().to_lowercase();
        if word.is_empty() {
            return &[];
        }
        self.by_word.get(word.as_str()).map(|labels| labels.as_slice()).unwrap_or(&[])
    }
}

/// Un résultat de `search_words` : le calque de la dénotation (rien pour un nom de la base entière), le nœud, son nom.
pub type WordHit = (Option<NodeId>, NodeId, String);

/// sort_hits — À quoi ça sert (D139) : l'ordre de présentation des résultats, le même sur la base, l'archive et les archives réunies :
/// les noms courts d'abord (« logging » avant « setup_logging »), puis le nom, puis les dénotations de portée (un nom lié dans un calque)
/// avant celles de la base entière, puis le calque, puis le nœud. Ce qu'elle fait : tri, doublons retirés, tronqué à `limit`.
pub fn sort_hits<Id: Ord + Copy>(mut hits: Vec<(Option<Id>, Id, String)>, limit: Option<usize>) -> Vec<(Option<Id>, Id, String)> {
    hits.sort_unstable_by(|left, right| {
        (left.2.chars().count(), &left.2, left.0.is_none(), left.0, left.1).cmp(&(right.2.chars().count(), &right.2, right.0.is_none(), right.0, right.1))
    });
    hits.dedup();
    if let Some(limit) = limit {
        hits.truncate(limit);
    }
    hits
}

// ═══════════════════════════════════ D141 : l'appartenance à un calque, pour une liste ═══════════════════════════════════

/// in_calque_many — À quoi ça sert (D141) : « lesquels de ces nœuds sont dans ce calque ? » en un appel, pour filtrer les résultats
/// d'une recherche par projet sans compter sur la contiguïté des ids.
/// Exemple : `in_calque_many(&[appel_de_log_py, appel_de_django], stdlib)` rend `[true, false]`.
/// Ce qu'elle fait : pour chaque nœud, remonte par `calque::parent` jusqu'au calque cherché (vrai), à un nœud déjà jugé (sa réponse), ou
/// à la racine (faux) ; chaque nœud de la chaîne reçoit la réponse (un mémo : deux nœuds d'un même fichier ne remontent le dossier
/// qu'une fois) ; la garde de `calque::path` contre un cycle (une archive abîmée).
pub fn in_calque_many<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], calque_node_id: NodeId) -> Vec<bool> {
    let mut verdicts: FxHashMap<NodeId, bool> = FxHashMap::default();
    let mut chain: Vec<NodeId> = Vec::new();
    node_ids
        .iter()
        .map(|&node_id| {
            chain.clear();
            let mut current_node_id = node_id;
            let verdict = loop {
                if current_node_id == calque_node_id {
                    break true;
                }
                if let Some(&known) = verdicts.get(&current_node_id) {
                    break known;
                }
                if chain.len() >= calque::PATH_GUARD || chain.contains(&current_node_id) {
                    break false;
                }
                chain.push(current_node_id);
                match calque::parent(reader, current_node_id) {
                    Some(parent_node_id) => current_node_id = parent_node_id,
                    None => break false,
                }
            };
            for &seen_node_id in &chain {
                verdicts.insert(seen_node_id, verdict);
            }
            verdict
        })
        .collect()
}

// ═══════════════════════════════════ la façade : les mêmes lectures sur la base chargée ═══════════════════════════════════

impl Names for crate::Takalaya {
    fn name_of(&self, node_id: NodeId) -> Option<&str> {
        self.name(node_id)
    }
    fn span_of(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory.span(node_id)
    }
    fn notion_of(&self, text: &str) -> Option<NodeId> {
        self.symbols.id_in(self.lang, text)
    }
    fn scoped_nodes_of(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        let Some(label_id) = self.symbols.label_of(self.lang, text) else { return Vec::new() };
        let mut entries = self.symbols.scoped_of(self.lang, label_id).to_vec();
        entries.sort_unstable();
        entries
    }
}

impl crate::Takalaya {
    /// parts_ordered — Exemple (D140) : `parts_ordered(affectation)` rend `[(cible#1, nom), (valeur, appel), (dans, log.py), (octet,
    /// 84)]` : l'ordre du texte, puis les parties sans étendue. Ce qu'elle fait : `form::parts_ordered` sur la base.
    pub fn parts_ordered(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        parts_ordered(&self.memory, self, compound_node_id)
    }

    /// form_key — Exemple (D138) : la clé de forme de `logging.getLogger(name)`, la même que celle de `os.path.join(a)` ; une notion ou un
    /// calque rend rien. Ce qu'elle fait : `form::form_key` sur la base.
    pub fn form_key(&self, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Option<u64> {
        form_key(&self.memory, self, compound_node_id, fixed_roles)
    }

    /// form_leaves — Exemple (D138) : `[logging, getLogger, name]` pour `logging.getLogger(name)` avec `attribut:contexte` fixé. Ce
    /// qu'elle fait : `form::form_leaves` sur la base.
    pub fn form_leaves(&self, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Vec<NodeId> {
        form_leaves(&self.memory, self, compound_node_id, fixed_roles)
    }

    /// form_index — Exemple (D138) : `form_index(&[contexte])` indexe tous les composés de la base. Ce qu'elle fait : `FormIndex::build`
    /// sur la base, jusqu'à `allocated()`.
    pub fn form_index(&self, fixed_roles: &[NodeId]) -> FormIndex {
        FormIndex::build(&self.memory, self, self.allocated(), fixed_roles)
    }

    /// in_calque_many — Exemple (D141) : `in_calque_many(&[a, b], poc)` rend `[true, false]`. Ce qu'elle fait : `form::in_calque_many`.
    pub fn in_calque_many(&self, node_ids: &[NodeId], calque_node_id: NodeId) -> Vec<bool> {
        in_calque_many(&self.memory, node_ids, calque_node_id)
    }

    /// search_words — À quoi ça sert (D139) : les nœuds dont un nom (dans la langue des textes) CONTIENT ce mot, au sens de `words_of` :
    /// `search_words("logger", None)` trouve « getLogger », « Logger », « logger_name » ; `denotations` ne trouve que le texte exact.
    /// Exemple : `search_words("logging", Some(3))` rend `[(Some(stdlib), logging, "logging"), …]` : (le calque où le nom est lié —
    /// rien pour un nom de la base entière —, le nœud, le nom), les noms courts d'abord. Un mot vide rend `[]`.
    /// Ce qu'elle fait : l'index des mots (`word_cache`, construit au premier appel, refait si la langue a reçu des étiquettes) ; pour
    /// chaque étiquette du mot, ses dénotations de portée (`scoped_of`) et ses dénotations de la base (`denotes_of`) ; `sort_hits`.
    pub fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<WordHit> {
        let labels = &self.symbols.langs[self.lang as usize].labels;
        let mut cache = self.word_cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if cache.as_ref().is_none_or(|index| index.label_count() != labels.len()) {
            *cache = Some(WordIndex::build(labels.iter().map(|label| &*label.text)));
        }
        let index = cache.as_ref().expect("construit juste au-dessus");
        let mut hits: Vec<WordHit> = Vec::new();
        for &label_id in index.labels_with(word) {
            let text = labels[label_id as usize].text.to_string();
            for &(calque_node_id, node_id) in self.symbols.scoped_of(self.lang, label_id) {
                hits.push((Some(calque_node_id), node_id, text.clone()));
            }
            for &(node_id, _) in self.symbols.denotes_of(self.lang, label_id) {
                hits.push((None, node_id, text.clone()));
            }
        }
        sort_hits(hits, limit)
    }
}

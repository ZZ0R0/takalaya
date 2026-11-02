//! L'arbre des calques (étape 11, takalaya V3 : F1, F8 ; D63, D64, D71).
//!
//! Un **calque** est ce qui contient : un nœud ordinaire de la base, `est→ calque`, avec une arête `dans→` vers son parent (aucune pour
//! une racine) et une arête `type→` vers son type, toutes dans la famille `nature` (D63). Ce qui change (le `Layer` de l'étape 8)
//! s'appelle une **version** (`lib.rs`, pas 5).
//!
//! Exemple, le projet de Cortex : `poc` (racine) → `ingestion/dates.py` → `est_date`. `parent(est_date) = dates.py`,
//! `path(est_date) = [est_date, dates.py, poc]`.
//!
//! Les lectures sont **génériques sur le trait `Read`** (`layer.rs`) : la même fonction lit la base (`Memory`), une vue à versions
//! (`View`, `Fold`) et l'archive mappée (`ArchivedView`). Elles ne lisent que deux tranches de la famille nature (`dans`, `type`) et
//! la partie `dans` d'un composé ancré (famille structure, D64). La façade (`impl Takalaya`, en bas) écrit et vérifie.
use crate::layer::Read;
use crate::memory::MemoryError;
use crate::reserved::{CALQUE, DANS, EST, IMPORTE, KIND, NOTION, RANG, ROLE, TYPE, VOCABULARY};
use crate::schema::Resolver;
use crate::symbols::SymbolError;
use crate::{Count, LangId, NodeId, Takalaya, TakalayaError};

/// La garde de `path` : un arbre de calques plus profond n'existe pas (un module, une classe, une méthode, un bloc : 5 étages).
pub(crate) const PATH_GUARD: usize = 4_096;

/// Une contrainte de `matching_any` : (famille, rôles possibles, nœuds possibles) — une seule paire (rôle, nœud) doit tenir.
pub type AnyConstraint = (u8, Vec<NodeId>, Vec<NodeId>);

// ═══════════════════════════════ les lectures génériques ═══════════════════════════════

/// has_nature_edge — À quoi ça sert : « ce nœud a-t-il l'arête `est→ nature` ? », lu à travers n'importe quel lecteur.
/// Exemple : `has_nature_edge(m, est_date, CALQUE)` vrai ; `has_nature_edge(m, army, CALQUE)` faux.
/// Ce qu'elle fait : l'arête (nature, `est`, nature), par `Read::has_edge`.
pub fn has_nature_edge<R: Read + ?Sized>(reader: &R, node_id: NodeId, nature_node_id: NodeId) -> bool {
    reader.has_edge(node_id, reader.layout().families.nature, EST, nature_node_id)
}

/// is_calque — À quoi ça sert : « ce nœud est-il un calque ? ». Exemple : vrai pour `dates.py`, faux pour une variable.
/// Ce qu'elle fait : rend `has_nature_edge(reader, node_id, CALQUE)`.
pub fn is_calque<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    has_nature_edge(reader, node_id, CALQUE)
}

/// parent — À quoi ça sert : le calque qui contient ce nœud.
/// Exemple : `parent(m, est_date)` rend `Some(dates.py)` ; `parent(m, poc)` rend rien (une racine) ; pour le composé
/// `retour{valeur: 0, dans: est_date}`, `Some(est_date)`.
/// Ce qu'elle fait : la partie `dans` du nœud s'il est un composé ancré (famille structure, D64) ; sinon la première cible de la
/// tranche (nature, `dans`), sans construire de liste (`first_link_of_family`) ; sinon rien.
pub fn parent<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId> {
    if let Some(calque_node_id) = reader.part(node_id, DANS) {
        return Some(calque_node_id);
    }
    let nature_family = reader.layout().families.nature;
    reader.first_link_of_family(node_id, nature_family, DANS)
}

/// path — À quoi ça sert : le chemin d'un nœud jusqu'à la racine de son arbre : l'ordre dans lequel un nom se résout (pas 3).
/// Exemple : `path(m, est_date)` rend `[est_date, dates.py, poc]` ; `path(m, poc)` rend `[poc]` ; un nœud hors de tout calque rend
/// `[ce nœud]`.
/// Ce qu'elle fait : le nœud, puis `parent` tant qu'il y en a un, avec la garde `PATH_GUARD` (un cycle ne peut pas s'écrire :
/// `put_in` le refuse ; la garde protège une archive abîmée).
pub fn path<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<NodeId> {
    let mut chain = vec![node_id];
    let mut current_node_id = node_id;
    while let Some(parent_node_id) = parent(reader, current_node_id) {
        if chain.len() >= PATH_GUARD || chain.contains(&parent_node_id) {
            break;
        }
        chain.push(parent_node_id);
        current_node_id = parent_node_id;
    }
    chain
}

/// roots — À quoi ça sert (D134) : les calques sans parent (le projet `poc`, le calque `résultats pytest`, les schémas), sans parcourir
/// tous les ids : ce que Cortex lit pour trouver un calque par son chemin (`resolve poc/ingestion/dates.py`).
/// Exemple : sur la base à deux calques de Cortex (491 044 ids), `roots(m)` rend `[schéma:python, poc, schéma:prose, …]` triés par id ;
/// `est_date` n'y est pas (son parent est `dates.py`).
/// Ce qu'elle fait : les sources de la tranche (nature, `est`) de `calque` — chaque calque porte `est→ calque` (D63) — gardées si
/// `parent` ne rend rien ; triées par id, sans doublon (l'ordre ne dépend que des ids : déterministe).
pub fn roots<R: Read + ?Sized>(reader: &R) -> Vec<NodeId> {
    let mut root_node_ids: Vec<NodeId> = reader
        .sources_of_family(CALQUE, reader.layout().families.nature, EST)
        .into_iter()
        .filter(|&node_id| parent(reader, node_id).is_none())
        .collect();
    root_node_ids.sort_unstable();
    root_node_ids.dedup();
    root_node_ids
}

/// is_in_subtree — À quoi ça sert : « ce nœud est-il dans ce calque, à un étage quelconque ? » (une version posée sur un calque ne
/// modifie que son sous-arbre, pas 5). Un calque est dans son propre sous-arbre.
/// Exemple : `is_in_subtree(m, est_date, poc)` vrai ; `is_in_subtree(m, est_date, vers_takalaya.py)` faux ;
/// `is_in_subtree(m, dates.py, dates.py)` vrai.
/// Ce qu'elle fait : rend `path(reader, node_id).contains(&calque_node_id)`.
pub fn is_in_subtree<R: Read + ?Sized>(reader: &R, node_id: NodeId, calque_node_id: NodeId) -> bool {
    path(reader, node_id).contains(&calque_node_id)
}

/// types_of — À quoi ça sert : les types posés sur un nœud par `type→` (un calque en a un ; une notion rangée, zéro ou plus).
/// Exemple : `types_of(m, est_date)` rend `[python_fonction]`.
/// Ce qu'elle fait : les cibles de la tranche (nature, `type`), dans l'ordre des ids.
pub fn types_of<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<NodeId> {
    let nature_family = reader.layout().families.nature;
    reader.links_of_family(node_id, nature_family, TYPE).into_iter().map(|(type_node_id, _)| type_node_id).collect()
}

/// is_schema_type — À quoi ça sert : « ce nœud est-il un type d'un schéma ? » (D67 : un type est `est→ type`).
/// Exemple : `is_schema_type(m, appel)` vrai quand `appel` a été déclaré par `declare_type` ; faux pour `army`.
/// Ce qu'elle fait : rend `has_nature_edge(reader, node_id, TYPE)`.
pub fn is_schema_type<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    has_nature_edge(reader, node_id, TYPE)
}

/// type_of — À quoi ça sert : le type d'un nœud, pour filtrer les membres d'un calque et pour les règles des schémas (pas 4).
/// Exemple : `type_of(m, est_date)` rend `Some(python_fonction)` ; pour `appel{fonction: est_date, dans: ecrire}` dont la tête `appel`
/// est un type d'un schéma, `Some(appel)` ; pour `build{agent: army}`, le type de `build` s'il en a un, sinon rien.
/// Ce qu'elle fait : 1. le premier type posé par `type→` ; 2. sinon, si le nœud est un composé : sa tête si elle est un type d'un
/// schéma, sinon le type de sa tête (récursif, borné à 64 têtes) ; 3. sinon rien.
pub fn type_of<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId> {
    let mut current_node_id = node_id;
    for _ in 0..64 {
        if let Some(&type_node_id) = types_of(reader, current_node_id).first() {
            return Some(type_node_id);
        }
        let head_node_id = reader.head(current_node_id)?;
        if is_schema_type(reader, head_node_id) {
            return Some(head_node_id);
        }
        current_node_id = head_node_id;
    }
    None
}

/// has_type — À quoi ça sert : le filtre de `members` : un nœud a ce type s'il le porte par `type→`, ou si c'est son type calculé.
/// Exemple : `has_type(m, est_date, python_fonction)` vrai.
/// Ce qu'elle fait : vrai si le type est parmi `types_of`, ou s'il vaut `type_of`.
pub fn has_type<R: Read + ?Sized>(reader: &R, node_id: NodeId, type_node_id: NodeId) -> bool {
    types_of(reader, node_id).contains(&type_node_id) || type_of(reader, node_id) == Some(type_node_id)
}

/// members — À quoi ça sert : ce qu'un calque contient directement, filtré par type si on le demande.
/// Exemple : `members(m, dates.py, Some(python_fonction))` rend `[est_date, autre]` ; `members(m, est_date, None)` rend ses
/// variables et ses lignes (les composés ancrés).
/// Ce qu'elle fait : 1. les sources de la tranche (nature, `dans`) — les notions et les sous-calques ; 2. celles de la tranche
/// (structure, `dans`) — les composés ancrés (D64) ; 3. triées par id, sans doublon ; 4. gardées si elles ont le type demandé.
pub fn members<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Vec<NodeId> {
    let families = reader.layout().families;
    let mut member_node_ids = reader.sources_of_family(calque_node_id, families.nature, DANS);
    member_node_ids.extend(reader.sources_of_family(calque_node_id, families.structure, DANS));
    member_node_ids.sort_unstable();
    member_node_ids.dedup();
    match type_node_id {
        Some(type_node_id) => member_node_ids.into_iter().filter(|&member_node_id| has_type(reader, member_node_id, type_node_id)).collect(),
        None => member_node_ids,
    }
}

/// ranks_of — À quoi ça sert (pas 3, D66) : les rangs d'un rôle : `argument#1`, `argument#2`… sont liés à `argument` par `rang→`.
/// Exemple : `ranks_of(m, argument)` rend `[argument#1, argument#2]` ; `ranks_of(m, fonction)` rend `[]`.
/// Ce qu'elle fait : les sources de la tranche (nature, `rang`) du rôle.
pub fn ranks_of<R: Read + ?Sized>(reader: &R, role_node_id: NodeId) -> Vec<NodeId> {
    reader.sources_of_family(role_node_id, reader.layout().families.nature, RANG)
}

/// general_role — À quoi ça sert (pas 3, D66) : le rôle général d'un rôle de rang ; un rôle sans rang est son propre général.
/// Exemple : `general_role(m, argument#2)` rend `argument` ; `general_role(m, fonction)` rend `fonction`.
/// Ce qu'elle fait : la première cible de la tranche (nature, `rang`) (`Read::first_link_of_family`, sans liste), sinon le rôle lui-même.
pub fn general_role<R: Read + ?Sized>(reader: &R, role_node_id: NodeId) -> NodeId {
    reader.first_link_of_family(role_node_id, reader.layout().families.nature, RANG).unwrap_or(role_node_id)
}

/// with_ranks — À quoi ça sert (pas 3, D66) : un rôle et tous ses rangs : ce que `matching` cherche quand on lui donne un rôle général.
/// Exemple : `with_ranks(m, argument)` rend `[argument, argument#1, argument#2]` ; `with_ranks(m, argument#1)` rend `[argument#1]`.
/// Ce qu'elle fait : le rôle, suivi de `ranks_of`.
pub fn with_ranks<R: Read + ?Sized>(reader: &R, role_node_id: NodeId) -> Vec<NodeId> {
    let mut role_node_ids = vec![role_node_id];
    role_node_ids.extend(ranks_of(reader, role_node_id));
    role_node_ids
}

/// imports_of — À quoi ça sert (pas 3, D65) : les calques qu'un calque importe (`importe→`), dans l'ordre des ids : l'ordre où leurs
/// portées sont regardées.
/// Exemple : après `import_calque(vers, dates)`, `imports_of(m, vers)` rend `[dates]`.
/// Ce qu'elle fait : les cibles de la tranche (nature, `importe`), triées.
pub fn imports_of<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Vec<NodeId> {
    let mut imported_node_ids: Vec<NodeId> =
        reader.links_of_family(calque_node_id, reader.layout().families.nature, IMPORTE).into_iter().map(|(node_id, _)| node_id).collect();
    imported_node_ids.sort_unstable();
    imported_node_ids
}

/// Ce que la remontée de la portée a trouvé (D65, D75, D76) : un nœud ; rien, et une règle `puis` a fermé la recherche (la base n'est
/// pas regardée : un nom inconnu d'un fichier Python n'est pas un mot de la prose) ; rien, et la recherche reste ouverte sur la base ;
/// ou plusieurs nœuds de même nom dans le premier calque qui le connaît (le type et le rôle `paramètre` d'un schéma, cherchés sans
/// dire la nature) : refusé, jamais choisi en silence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scoped {
    Found(NodeId),
    Closed,
    Open,
    Ambiguous { calque: NodeId, candidates: Vec<NodeId> },
}

/// Ce qu'un nom désigne dans UN calque (D76) : rien, un nœud, ou plusieurs homonymes. La forme sans allocation du cas courant (un ou
/// aucun) : `lookup` est appelée à chaque étage de chaque résolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    None,
    One(NodeId),
    Many(Vec<NodeId>),
}

impl Lookup {
    /// from_candidates — À quoi ça sert (D76) : ranger une liste de candidats. Exemple : `[]` → `None`, `[7001]` → `One(7001)`,
    /// `[120, 121]` → `Many([120, 121])`. Ce qu'elle fait : selon la longueur.
    pub fn from_candidates(mut candidates: Vec<NodeId>) -> Lookup {
        match candidates.len() {
            0 => Lookup::None,
            1 => Lookup::One(candidates.pop().unwrap()),
            _ => Lookup::Many(candidates),
        }
    }
}

/// lookup_with_imports — Ce qu'elle fait : la portée propre d'un calque, puis celle de chacun de ses importés (`imports_of`) ; le
/// premier qui connaît le nom (un nœud, ou des homonymes) gagne.
fn lookup_with_imports<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId, lookup: &dyn Fn(NodeId) -> Lookup) -> (NodeId, Lookup) {
    let own = lookup(calque_node_id);
    if own != Lookup::None {
        return (calque_node_id, own);
    }
    for imported_node_id in imports_of(reader, calque_node_id) {
        let found = lookup(imported_node_id);
        if found != Lookup::None {
            return (imported_node_id, found);
        }
    }
    (calque_node_id, Lookup::None)
}

/// scoped_from — Ce qu'elle fait : ce qu'un étage trouvé rend : `Found` pour un nœud, `Ambiguous` pour des homonymes (D76).
fn scoped_from(calque_node_id: NodeId, found: Lookup) -> Option<Scoped> {
    match found {
        Lookup::None => None,
        Lookup::One(node_id) => Some(Scoped::Found(node_id)),
        Lookup::Many(candidates) => Some(Scoped::Ambiguous { calque: calque_node_id, candidates }),
    }
}

/// resolve_scoped — À quoi ça sert (pas 3, D65 ; D75) : la portée lexicale, sans la base : le premier étage qui connaît le nom, en
/// suivant les règles de portée que le schéma du corpus écrit comme données. La prose n'a pas de règle : elle remonte tout le chemin.
/// Exemple : `resolve_scoped(m, est_date, &|c| portée(c, "FORME_DATE"))` rend `Found` de la constante de `dates.py` (deuxième étage) ;
/// depuis `ecrire_operation` après `import_calque(vers, dates)`, `est_date` se trouve par l'import de `vers`. Avec les règles de
/// `schéma:python` (`classe →invisible_depuis→ calque`, `fichier →puis→ python:natifs`) : un `a` lu dans une méthode saute le `a`
/// de la classe et rend celui du fichier ; `len` lu dans une fonction rend le natif ; un nom absent du fichier et des natifs rend
/// `Closed` (ni le dossier, ni le projet, ni la base).
/// Ce qu'elle fait :
///   1. le chemin (`path`) ; le calque de départ = le premier nœud du chemin qui est un calque, et son type `D` (`type_of`) ;
///   2. pour chaque nœud du chemin, du départ vers la racine : s'il est un calque AU-DESSUS du calque de départ et que son type porte
///      `invisible_depuis{D}` ou `invisible_depuis{calque}` (la nature `calque` : « depuis tout calque qu'il contient »), sa portée et ses
///      importés sont sautés ; sinon, la portée propre, puis celle de chaque importé (un importé n'apporte que sa portée propre, pas
///      celle de ses parents) ; le premier trouvé gagne (`Found`) ;
///   3. si ce calque a un type qui porte `puis{C}` (une ou plusieurs cibles, par id croissant) : la portée de chaque C et de ses
///      importés ; trouvé, `Found` ; sinon `Closed` — la remontée s'arrête là ;
///   4. au bout du chemin, `Open` (l'appelant regarde la base).
///
/// Un étage qui connaît le nom sous plusieurs nœuds (D76 : le type et le rôle `paramètre` d'un schéma) rend `Ambiguous` : la recherche
/// s'arrête là, sans choisir. Chercher en disant la nature (`resolve_name_as`) filtre les candidats avant (`lookup`).
///
/// `lookup` est la portée d'UN calque, lue dans `Symbols` (natif ou archivé : l'appelant la fournit) ; les règles sont des nœuds
/// (D79), lues par le résolveur (`resolver` : le cache de la façade, ou `schema::uncached` pour l'archive et une version), héritage
/// compris (D81) : `classe →invisible_depuis→ classe` s'écrit (une règle rangée dans `classe`, pas une arête réflexive).
pub fn resolve_scoped<R: Read + ?Sized>(reader: &R, resolver: Resolver, from_node_id: NodeId, lookup: &dyn Fn(NodeId) -> Lookup) -> Scoped {
    let chain = path(reader, from_node_id);
    let start = chain.iter().position(|&node_id| is_calque(reader, node_id));
    let start_type_node_id = start.and_then(|start_index| type_of(reader, chain[start_index]));
    for (index, &calque_node_id) in chain.iter().enumerate() {
        let calque_type_node_id = if is_calque(reader, calque_node_id) { type_of(reader, calque_node_id) } else { None };
        let hidden = match (start, calque_type_node_id) {
            (Some(start_index), Some(calque_type_node_id)) if index > start_index => {
                let hidden_from = &resolver(calque_type_node_id).hidden_from;
                hidden_from.contains(&CALQUE) || start_type_node_id.is_some_and(|start_type_node_id| hidden_from.contains(&start_type_node_id))
            }
            _ => false,
        };
        if !hidden {
            let (where_node_id, found) = lookup_with_imports(reader, calque_node_id, lookup);
            if let Some(scoped) = scoped_from(where_node_id, found) {
                return scoped;
            }
        }
        if let Some(calque_type_node_id) = calque_type_node_id {
            let then_node_ids = resolver(calque_type_node_id).then.clone();
            if !then_node_ids.is_empty() {
                for then_node_id in then_node_ids {
                    let (where_node_id, found) = lookup_with_imports(reader, then_node_id, lookup);
                    if let Some(scoped) = scoped_from(where_node_id, found) {
                        return scoped;
                    }
                }
                return Scoped::Closed;
            }
        }
    }
    Scoped::Open
}

/// visible_stages — À quoi ça sert (D142) : les calques qu'une résolution de nom consulte depuis un nœud, DANS L'ORDRE EXACT de
/// `resolve_scoped` : à chaque étage du chemin qui n'est pas caché par `invisible_depuis`, le calque puis ses importés ; après un calque
/// dont le type porte `puis{C}`, les C et leurs importés, et la liste s'arrête (`closed` vrai : la base n'est pas regardée).
/// Exemple : depuis une méthode de `C` dans `m.py` avec les règles de `schéma:python` : `([methode, m.py, python:natifs], true)` — la
/// classe est sautée, le dossier et le projet aussi (la règle `puis` du fichier ferme) ; sans règle : `([methode, C, m.py, projet],
/// false)`.
/// Ce qu'elle fait : le même parcours que `resolve_scoped`, sans chercher de nom : les calques dans l'ordre où leur portée serait lue.
pub fn visible_stages<R: Read + ?Sized>(reader: &R, resolver: Resolver, from_node_id: NodeId) -> (Vec<NodeId>, bool) {
    let chain = path(reader, from_node_id);
    let start = chain.iter().position(|&node_id| is_calque(reader, node_id));
    let start_type_node_id = start.and_then(|start_index| type_of(reader, chain[start_index]));
    let mut stages: Vec<NodeId> = Vec::new();
    let push_with_imports = |stages: &mut Vec<NodeId>, calque_node_id: NodeId| {
        stages.push(calque_node_id);
        stages.extend(imports_of(reader, calque_node_id));
    };
    for (index, &calque_node_id) in chain.iter().enumerate() {
        let calque_type_node_id = if is_calque(reader, calque_node_id) { type_of(reader, calque_node_id) } else { None };
        let hidden = match (start, calque_type_node_id) {
            (Some(start_index), Some(calque_type_node_id)) if index > start_index => {
                let hidden_from = &resolver(calque_type_node_id).hidden_from;
                hidden_from.contains(&CALQUE) || start_type_node_id.is_some_and(|start_type_node_id| hidden_from.contains(&start_type_node_id))
            }
            _ => false,
        };
        if !hidden {
            push_with_imports(&mut stages, calque_node_id);
        }
        if let Some(calque_type_node_id) = calque_type_node_id {
            let then_node_ids = resolver(calque_type_node_id).then.clone();
            if !then_node_ids.is_empty() {
                for then_node_id in then_node_ids {
                    push_with_imports(&mut stages, then_node_id);
                }
                return (stages, true);
            }
        }
    }
    (stages, false)
}

/// Un nom visible (D142) : le nom, le nœud qu'il désigne, le calque dont la portée le lie.
pub type VisibleName = (String, NodeId, NodeId);

/// visible_names — À quoi ça sert (D142) : TOUS les noms visibles depuis un nœud, en une lecture, dans l'ordre où `resolve_name` les
/// trouverait : étage par étage (`visible_stages`), et dans un étage par nom ; un nom déjà vu à un étage plus proche cache celui d'un étage
/// plus loin (l'ombre : le `a` de la fonction cache le `a` du fichier). `excluded` : des sous-arbres à ignorer (D146 : le trou d'un
/// exercice) : un étage qui est dans un sous-arbre exclu n'est pas lu, et un nœud lié qui est dans un sous-arbre exclu n'est pas visible —
/// le nom est alors pris à l'étage suivant, comme si le trou n'existait pas.
/// Exemple : depuis `getLogger` dans `log.py` : `[("name", le paramètre, getLogger), ("logger", la cible, log.py), ("getLogger", la
/// fonction, log.py), …]`. Les mots de la base entière (la prose, les natifs non rangés) n'y sont pas : quand la liste n'est pas fermée
/// (`closed` faux), un nom absent peut encore se résoudre dans la base (`id`).
/// Ce qu'elle fait : `visible_stages` ; pour chaque étage retenu, `scope_of(calque)` (les (nom, nœud) de sa portée, fournis par la façade
/// ou l'archive : la base, ou la base vue par une version) triés par (nom, nœud) ; chaque nom pas encore vu est retenu avec son calque.
pub fn visible_names<R: Read + ?Sized>(
    reader: &R,
    resolver: Resolver,
    from_node_id: NodeId,
    excluded: &[NodeId],
    scope_of: &dyn Fn(NodeId) -> Vec<(String, NodeId)>,
) -> Vec<VisibleName> {
    let (stages, _) = visible_stages(reader, resolver, from_node_id);
    let is_excluded = |node_id: NodeId| excluded.iter().any(|&excluded_node_id| is_in_subtree(reader, node_id, excluded_node_id));
    let mut seen: rustc_hash::FxHashSet<String> = rustc_hash::FxHashSet::default();
    let mut visible: Vec<VisibleName> = Vec::new();
    for calque_node_id in stages {
        if is_excluded(calque_node_id) {
            continue;
        }
        let mut entries = scope_of(calque_node_id);
        entries.sort_unstable();
        entries.dedup();
        for (name, node_id) in entries {
            if seen.contains(&name) || is_excluded(node_id) {
                continue;
            }
            seen.insert(name.clone());
            visible.push((name, node_id, calque_node_id));
        }
    }
    visible
}

/// matching_any — À quoi ça sert (pas 3, D66) : la subsomption avec des ALTERNATIVES, sur n'importe quel lecteur : chaque contrainte
/// est (famille, rôles, nœuds) et vaut « le candidat a une arête (famille, r, n) pour un r et un n de ces listes ». C'est ce qui
/// permet qu'un rôle général vaille tous ses rangs, et la forme « par étiquettes » (les nœuds = toutes les dénotations d'un nom).
/// Exemple : `matching_any(m, &[(0, vec![kind], vec![appel]), (0, vec![argument, argument#1, argument#2], vec![a])], &[])` rend
/// les deux appels de T11.9.
/// Ce qu'elle fait : l'algorithme de `Memory::matching` (roadmap 02 §8.2) : 1. rien sans contrainte ; 2. les candidats de chaque
/// contrainte : pour chaque nœud n (et, dans la famille des structures, chaque groupe dont n est la tête : `occurrences(n, kind)`),
/// pour chaque rôle r, les sources de la tranche (famille, r) de n ; triés, sans doublon ; 3. l'intersection, depuis la liste la plus
/// courte ; 4. les candidats qui ont une paire interdite (`forbidden`, lue dans la famille des structures) sont écartés.
pub fn matching_any<R: Read + ?Sized>(reader: &R, constraints: &[(u8, Vec<NodeId>, Vec<NodeId>)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
    if constraints.is_empty() {
        return Vec::new();
    }
    let layout = reader.layout();
    let mut candidate_sets: Vec<Vec<NodeId>> = constraints
        .iter()
        .map(|(family, role_node_ids, node_ids)| {
            let mut candidates: Vec<NodeId> = Vec::new();
            for &node_id in node_ids {
                let mut targets = vec![node_id];
                if *family == layout.families.structure {
                    targets.extend(reader.occurrences(node_id, layout.kind));
                }
                for &target_node_id in &targets {
                    for &role_node_id in role_node_ids {
                        candidates.extend(reader.sources_of_family(target_node_id, *family, role_node_id));
                    }
                }
            }
            candidates.sort_unstable();
            candidates.dedup();
            candidates
        })
        .collect();
    candidate_sets.sort_by_key(|candidates| candidates.len());
    let (smallest_set, other_sets) = candidate_sets.split_first().unwrap();
    smallest_set
        .iter()
        .copied()
        .filter(|candidate_node_id| other_sets.iter().all(|candidates| candidates.binary_search(candidate_node_id).is_ok()))
        .filter(|&candidate_node_id| {
            !forbidden.iter().any(|&(role_node_id, part_node_id)| {
                reader
                    .links_of_family(candidate_node_id, layout.families.structure, role_node_id)
                    .iter()
                    .any(|&(target_node_id, _)| target_node_id == part_node_id)
            })
        })
        .collect()
}

/// expand_forbidden — À quoi ça sert (pas 3, D66) : une paire interdite sur un rôle général interdit aussi ses rangs.
/// Exemple : `[(argument, b)]` devient `[(argument, b), (argument#1, b), (argument#2, b)]`.
/// Ce qu'elle fait : pour chaque paire, une paire par rôle de `with_ranks`.
pub fn expand_forbidden<R: Read + ?Sized>(reader: &R, forbidden: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)> {
    forbidden
        .iter()
        .flat_map(|&(role_node_id, part_node_id)| with_ranks(reader, role_node_id).into_iter().map(move |any_role_node_id| (any_role_node_id, part_node_id)))
        .collect()
}

/// ranked_constraints — À quoi ça sert (D66) : les contraintes de `matching` quand un rôle demandé ou interdit a des rangs : chaque
/// contrainte devient une alternative (le rôle et ses rangs). Le pas commun de `Takalaya::matching` et `ArchivedView::matching`.
/// Exemple : `(Some(appel), [(argument, a)])` donne `[(structure, [kind], [appel]), (structure, [argument, argument#1, argument#2],
/// [a])]` ; sans aucun rang dans les rôles, rend rien (l'appelant garde la voie de l'étape 2).
/// Ce qu'elle fait : rien si aucun rôle de `parts` ni de `forbidden` n'a de rang ; sinon les contraintes (structure, kind, tête),
/// (structure, `with_ranks(rôle)`, partie), (nature, est, nature).
pub fn ranked_constraints<R: Read + ?Sized>(
    reader: &R,
    head_node_id: Option<NodeId>,
    parts: &[(NodeId, NodeId)],
    forbidden: &[(NodeId, NodeId)],
    natures: &[NodeId],
) -> Option<Vec<AnyConstraint>> {
    if !parts.iter().chain(forbidden).any(|&(role_node_id, _)| !ranks_of(reader, role_node_id).is_empty()) {
        return None;
    }
    let families = reader.layout().families;
    let mut constraints: Vec<(u8, Vec<NodeId>, Vec<NodeId>)> = Vec::new();
    if let Some(head_node_id) = head_node_id {
        constraints.push((families.structure, vec![KIND], vec![head_node_id]));
    }
    for &(role_node_id, part_node_id) in parts {
        constraints.push((families.structure, with_ranks(reader, role_node_id), vec![part_node_id]));
    }
    for &nature_node_id in natures {
        constraints.push((families.nature, vec![EST], vec![nature_node_id]));
    }
    Some(constraints)
}

// ═══════════════════════════════ F9 : les comptes par sous-arbre (D72) ═══════════════════════════════

/// subtree_compounds — À quoi ça sert (F9) : les composés ancrés dans un calque ou dans un de ses descendants : ce que somment les
/// comptes d'un sous-arbre.
/// Exemple : le corpus K contient les articles A et B, chacun avec `courir{agent: chat}` : `subtree_compounds(m, K)` rend les deux
/// composés ; `subtree_compounds(m, A)` le premier.
/// Ce qu'elle fait : une pile de calques à visiter, partant de celui-ci ; pour chaque membre (`members`) pas encore vu : gardé s'il est
/// un composé, empilé s'il est un calque ; trié par id.
pub fn subtree_compounds<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Vec<NodeId> {
    let mut to_visit = vec![calque_node_id];
    let mut seen: rustc_hash::FxHashSet<NodeId> = rustc_hash::FxHashSet::default();
    let mut compound_node_ids = Vec::new();
    while let Some(current_node_id) = to_visit.pop() {
        for member_node_id in members(reader, current_node_id, None) {
            if !seen.insert(member_node_id) {
                continue;
            }
            if reader.is_compound(member_node_id) {
                compound_node_ids.push(member_node_id);
            }
            if is_calque(reader, member_node_id) {
                to_visit.push(member_node_id);
            }
        }
    }
    compound_node_ids.sort_unstable();
    compound_node_ids
}

/// projection_of — À quoi ça sert (F9) : ce que la projection d'un composé écrit dans le profil (D44), sans l'écrire : la règle de
/// `Memory::project`, lue à travers n'importe quel lecteur.
/// Exemple : `courir{agent: chat, dans: A}` lu 1 fois rend `[(chat, agent, courir, 1)]` ; la partie d'ancrage ne donne rien, ni
/// l'octet d'une occurrence (D74).
/// Ce qu'elle fait : la tête et le compte du composé ; pour chaque (rôle, partie) sauf les parties d'identité (`layout.projects` :
/// l'ancrage, l'octet d'une occurrence) : la partie, puis sa tête, la tête de sa tête…, chaque nœud différent de la tête du composé
/// donnant (nœud, rôle, tête, compte).
pub fn projection_of<R: Read + ?Sized>(reader: &R, compound_node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId, Count)> {
    let Some(head_node_id) = reader.head(compound_node_id) else { return Vec::new() };
    let count = reader.compound_count(compound_node_id).unwrap_or(0);
    let layout = reader.layout();
    if !layout.projects_head(head_node_id) {
        return Vec::new(); // une règle de schéma (D79) ne se projette pas
    }
    let mut projected = Vec::new();
    for (role_node_id, part_node_id) in reader.parts(compound_node_id) {
        if !layout.projects(role_node_id) {
            continue;
        }
        let mut current_node_id = part_node_id;
        for _ in 0..64 {
            if current_node_id != head_node_id {
                projected.push((current_node_id, role_node_id, head_node_id, count));
            }
            match reader.head(current_node_id) {
                Some(next_head_node_id) => current_node_id = next_head_node_id,
                None => break,
            }
        }
    }
    projected
}

/// subtree_profile — À quoi ça sert (F9, D72) : le profil d'un sous-arbre : la somme des projections de ses composés. « Tout
/// Wikipédia » est la somme des articles.
/// Exemple : pour le corpus K de deux articles, `subtree_profile(m, K)[(chat, agent, courir)]` vaut 2 ; pour A, 1.
/// Ce qu'elle fait : pour chaque composé de `subtree_compounds`, chaque quadruplet de `projection_of`, le compte additionné sous
/// (source, rôle, cible).
pub fn subtree_profile<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> rustc_hash::FxHashMap<(NodeId, NodeId, NodeId), Count> {
    let mut profile: rustc_hash::FxHashMap<(NodeId, NodeId, NodeId), Count> = rustc_hash::FxHashMap::default();
    for compound_node_id in subtree_compounds(reader, calque_node_id) {
        for (source_node_id, role_node_id, target_node_id, count) in projection_of(reader, compound_node_id) {
            *profile.entry((source_node_id, role_node_id, target_node_id)).or_insert(0) += count;
        }
    }
    profile
}

// ═══════════════════════════════ la façade : écrire et lire les calques ═══════════════════════════════

impl Takalaya {
    /// check_calque — À quoi ça sert : le refus commun des écritures qui visent un calque : il doit exister et être un calque.
    /// Exemple : `check_calque(dates)` rend `Ok(())` ; `check_calque(999_999)` rend `Err(Memory(NENode))` ; `check_calque(army)`
    /// rend `Err(NotACalque(army))`.
    /// Ce qu'elle fait : `NENode` si le nœud n'existe pas ; `NotACalque` s'il n'a pas `est→ calque`.
    pub(crate) fn check_calque(&self, calque_node_id: NodeId) -> Result<(), TakalayaError> {
        if !self.memory.exists(calque_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if !is_calque(&self.memory, calque_node_id) {
            return Err(TakalayaError::NotACalque(calque_node_id));
        }
        Ok(())
    }

    /// link_fact — À quoi ça sert : écrire une arête de la famille nature (un fait posé, compte 1) si elle n'y est pas déjà : `dans→`,
    /// `type→`, `importe→`, `rang→`, les règles. Écrire deux fois le même fait ne change rien.
    /// Exemple : `link_fact(est_date, DANS, dates)` écrit l'arête ; un second appel ne fait rien.
    /// Ce qu'elle fait : lit la famille nature ; si l'arête manque, `Memory::link` avec le compte 1.
    pub(crate) fn link_fact(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), TakalayaError> {
        let nature_family = self.families().nature;
        if !self.memory.has(source_node_id, nature_family, role_node_id, target_node_id) {
            self.memory.link(source_node_id, nature_family, role_node_id, target_node_id, 1)?;
        }
        Ok(())
    }

    /// create_calque — À quoi ça sert : créer un calque : un nœud neuf qui contiendra des notions, des composés, d'autres calques.
    /// Exemple : `create_calque(None, projet, "poc")` rend le calque racine `poc`, nommé dans la base (`id("poc")` le rend) ;
    /// `create_calque(Some(poc), python_fichier, "ingestion/dates.py")` rend `dates.py`, nommé dans la portée de `poc`
    /// (`id("ingestion/dates.py")` rend rien, `name(dates)` rend le nom). Refus, sans rien allouer : un parent ou un type inexistant
    /// (`Memory(NENode)`), un parent qui n'est pas un calque (`NotACalque`), un nom vide (`Symbol(EmptyName)`), un nom déjà pris dans
    /// la portée du parent (`Symbol(ScopeTaken)`), un type que le schéma du parent ne permet pas d'y ranger (pas 4).
    /// Ce qu'elle fait : 1. les refus ; 2. un id neuf, `touch` ; 3. `est→ calque` (par `declare`), `type→ type`, `dans→ parent`
    /// (famille nature) ; 4. le nom : dans la portée du parent (`Symbols::denote_scoped`, langue des textes) ou, pour une racine,
    /// dans la base (`Symbols::bind`) ; 5. rend l'id.
    pub fn create_calque(&mut self, parent_node_id: Option<NodeId>, type_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.create_calque_in(parent_node_id, type_node_id, name, self.lang)
    }

    /// create_calque_in — Ce qu'elle fait : `create_calque`, le nom écrit dans la langue donnée (les schémas sont nommés dans le
    /// vocabulaire, `declare_schema`).
    pub(crate) fn create_calque_in(&mut self, parent_node_id: Option<NodeId>, type_node_id: NodeId, name: &str, lang_id: LangId) -> Result<NodeId, TakalayaError> {
        if name.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        if !self.memory.exists(type_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if let Some(parent_node_id) = parent_node_id {
            self.check_calque(parent_node_id)?;
            self.check_contains(parent_node_id, type_node_id, None)?;
            if let Some(label_id) = self.symbols.label_of(lang_id, name)
                && let Some(existing) = self.symbols.scoped_get(lang_id, label_id, parent_node_id)
            {
                return Err(crate::symbols::SymbolError::ScopeTaken { text: name.to_string(), calque: parent_node_id, existing }.into());
            }
        }
        let calque_node_id = self.ids.next();
        self.memory.touch(calque_node_id);
        self.declare(calque_node_id, CALQUE)?;
        self.link_fact(calque_node_id, TYPE, type_node_id)?;
        match parent_node_id {
            Some(parent_node_id) => {
                self.link_fact(calque_node_id, DANS, parent_node_id)?;
                self.symbols.denote_scoped(lang_id, name, parent_node_id, calque_node_id)?;
            }
            None => {
                self.symbols.bind(lang_id, name, calque_node_id)?;
            }
        }
        Ok(calque_node_id)
    }

    /// put_in — À quoi ça sert : ranger un nœud existant (une variable, une personne d'un article) dans un calque, avec un type si on
    /// en donne un.
    /// Exemple : `put_in(b, calcul, Some(variable))` : `calque_parent(b)` rend `calcul`, `calque_type(b)` rend `variable` ; le même
    /// appel encore ne change rien. Refus : un nœud ou un type inexistant (`Memory(NENode)`), une cible qui n'est pas un calque
    /// (`NotACalque`), un nœud déjà rangé ailleurs (`AlreadyInCalque { node, calque }` : l'arbre a un parent par nœud), un rangement
    /// qui fermerait un cycle (`Cycle(nœud)` : `put_in(poc, est_date)`, ou un calque dans lui-même), un type que le schéma du calque
    /// ne permet pas d'y ranger (pas 4).
    /// Ce qu'elle fait : 1. les refus ; 2. `dans→ calque` et, si un type est donné, `type→ type` (`link_fact`).
    pub fn put_in(&mut self, node_id: NodeId, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Result<(), TakalayaError> {
        if !self.memory.exists(node_id) || type_node_id.is_some_and(|type_node_id| !self.memory.exists(type_node_id)) {
            return Err(MemoryError::NENode.into());
        }
        self.check_calque(calque_node_id)?;
        if path(&self.memory, calque_node_id).contains(&node_id) {
            return Err(TakalayaError::Cycle(node_id));
        }
        if let Some(existing_calque_node_id) = parent(&self.memory, node_id)
            && existing_calque_node_id != calque_node_id
        {
            return Err(TakalayaError::AlreadyInCalque { node: node_id, calque: existing_calque_node_id });
        }
        if let Some(type_node_id) = type_node_id {
            self.check_contains(calque_node_id, type_node_id, Some(node_id))?;
        }
        if crate::schema::is_entry_nature(&self.memory, node_id) {
            self.forget_rules(); // une entrée rangée ailleurs : son schéma, son type propriétaire changent (D80)
        }
        self.link_fact(node_id, DANS, calque_node_id)?;
        if let Some(type_node_id) = type_node_id {
            self.link_fact(node_id, TYPE, type_node_id)?;
        }
        Ok(())
    }

    /// compound_in — À quoi ça sert : un composé ancré dans un calque (D64) : sa partie `dans: calque` est dans son squelette, donc
    /// son identité dépend du calque — deux occurrences d'une même ligne de code dans deux fonctions restent deux nœuds.
    /// Exemple : `compound_in(est_date, retour, &[(valeur, n0)], 1)` rend (#80, vrai) ; le même dans `autre` rend (#81, vrai) ; le
    /// premier appel encore rend (#80, faux), compté 2. Refus, sans rien allouer : un calque inexistant ou qui n'en est pas un, une
    /// règle du schéma du calque violée (pas 4), et tous les refus de `compound`.
    /// Ce qu'elle fait : 1. `check_calque` ; 2. les règles du schéma (`check_compound`, pas 4) ; 3. les parties, plus `(DANS,
    /// calque)` ; 4. rend `self.compound(tête, parties, compte)`.
    pub fn compound_in(&mut self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
        self.check_calque(calque_node_id)?;
        self.check_compound(calque_node_id, head_node_id, parts)?;
        let mut anchored_parts = parts.to_vec();
        anchored_parts.push((DANS, calque_node_id));
        self.compound(head_node_id, &anchored_parts, count)
    }

    /// event_in — À quoi ça sert : `event` ancré dans un calque : une phrase d'un article de Wikipédia, dont la tête est un verbe (la
    /// nature `verbe` de `schéma:prose`, créé au premier besoin, D84).
    /// Exemple : `event_in(article, born, &[(agent, john)])` déclare `born` verbe et rend le composé ancré.
    /// Ce qu'elle fait : refuse une tête inexistante (`NENode`) ; vérifie le calque et les règles de son schéma AVANT d'écrire quoi
    /// que ce soit (hormis `schéma:prose`, s'il manquait) ; déclare la tête `verbe` si elle ne l'est pas ; rend l'id de
    /// `compound_in(calque, tête, parties, 1)`.
    pub fn event_in(&mut self, calque_node_id: NodeId, verb_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
        if !self.memory.exists(verb_node_id) {
            return Err(MemoryError::NENode.into());
        }
        self.check_calque(calque_node_id)?;
        self.check_compound(calque_node_id, verb_node_id, parts)?; // vérifier avant d'écrire la nature du verbe
        let verbe = self.prose()?.verbe;
        if !self.is(verb_node_id, verbe) {
            self.declare(verb_node_id, verbe)?;
        }
        Ok(self.compound_in(calque_node_id, verb_node_id, parts, 1)?.0)
    }

    /// calque_parent — Exemple : `calque_parent(est_date)` rend `Some(dates)`. Ce qu'elle fait : `parent(&self.memory, …)`.
    pub fn calque_parent(&self, node_id: NodeId) -> Option<NodeId> {
        parent(&self.memory, node_id)
    }

    /// root_calques — Exemple (D134) : `root_calques()` rend `[poc, résultats pytest, schéma:python…]` triés par id. Ce qu'elle fait :
    /// `roots(&self.memory)`.
    pub fn root_calques(&self) -> Vec<NodeId> {
        roots(&self.memory)
    }

    /// calque_path — Exemple : `calque_path(est_date)` rend `[est_date, dates, poc]`. Ce qu'elle fait : `path(&self.memory, …)`.
    pub fn calque_path(&self, node_id: NodeId) -> Vec<NodeId> {
        path(&self.memory, node_id)
    }

    /// calque_members — Exemple : `calque_members(dates, Some(python_fonction))` rend `[est_date, autre]`.
    /// Ce qu'elle fait : `members(&self.memory, …)`.
    pub fn calque_members(&self, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Vec<NodeId> {
        members(&self.memory, calque_node_id, type_node_id)
    }

    /// calque_type — Exemple : `calque_type(est_date)` rend `Some(python_fonction)`. Ce qu'elle fait : `type_of(&self.memory, …)`.
    pub fn calque_type(&self, node_id: NodeId) -> Option<NodeId> {
        type_of(&self.memory, node_id)
    }

    /// is_in_calque — Exemple : `is_in_calque(est_date, poc)` vrai, `is_in_calque(est_date, vers)` faux.
    /// Ce qu'elle fait : `is_in_subtree(&self.memory, …)`.
    pub fn is_in_calque(&self, node_id: NodeId, calque_node_id: NodeId) -> bool {
        is_in_subtree(&self.memory, node_id, calque_node_id)
    }

    /// callers — À quoi ça sert : F8, « qui appelle `est_date` ? » sans parcourir les fichiers : les composés qui ont la cible en
    /// partie à ce rôle (ou à un de ses rangs), chacun avec le calque qui le contient. Le rôle est un argument (D56) : takalaya ne
    /// connaît pas « appelle ».
    /// Exemple : `callers(est_date, fonction)` rend `[(l'appel, Some(ecrire_operation))]` ; l'étendue de l'appel se lit par `span`
    /// (pas 5).
    /// Ce qu'elle fait : pour le rôle et chacun de ses rangs (`with_ranks`), `occurrences(cible, rôle)` (le miroir entrant, D57) ;
    /// triées par id, sans doublon ; chacune avec `parent`.
    pub fn callers(&self, target_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Option<NodeId>)> {
        let mut occurrence_node_ids: Vec<NodeId> = with_ranks(&self.memory, role_node_id)
            .into_iter()
            .flat_map(|any_role_node_id| self.memory.occurrences(target_node_id, any_role_node_id))
            .collect();
        occurrence_node_ids.sort_unstable();
        occurrence_node_ids.dedup();
        occurrence_node_ids.into_iter().map(|occurrence_node_id| (occurrence_node_id, parent(&self.memory, occurrence_node_id))).collect()
    }

    // ════ pas 3 : la portée (F2, D65) ════

    /// intern_in_calque — À quoi ça sert : le tampon, dans un calque : le nœud qu'un nom désigne DANS ce calque, créé s'il manque. Une
    /// variable d'une fonction, une personne d'un article (« John Stafford » dans l'article de John Stafford).
    /// Exemple : `intern_in_calque(calcul, "b", Some(variable))` rend #7001 ; le même appel rend #7001 encore ;
    /// `intern_in_calque(double, "b", …)` rend un autre nœud, #7002 ; `id("b")` rend rien (la base ne voit pas ces noms).
    /// Ce qu'elle fait : 1. `check_calque`, le nom non vide ; 2. si le calque a déjà ce nom dans sa portée propre, rend son nœud (en
    /// lui ajoutant le type demandé) ; 3. sinon : le type doit exister et le schéma du calque doit permettre de l'y ranger (pas 4) ;
    /// un id neuf, `touch`, nature `notion`, le nom dans la portée du calque (langue des textes), `dans→ calque`, `type→ type`.
    pub fn intern_in_calque(&mut self, calque_node_id: NodeId, text: &str, type_node_id: Option<NodeId>) -> Result<NodeId, TakalayaError> {
        self.check_calque(calque_node_id)?;
        if text.is_empty() {
            return Err(SymbolError::EmptyName.into());
        }
        if type_node_id.is_some_and(|type_node_id| !self.memory.exists(type_node_id)) {
            return Err(MemoryError::NENode.into());
        }
        if let Some(label_id) = self.symbols.label_of(self.lang, text)
            && let Some(existing_node_id) = self.symbols.scoped_get(self.lang, label_id, calque_node_id)
        {
            if let Some(type_node_id) = type_node_id {
                self.link_fact(existing_node_id, TYPE, type_node_id)?;
            }
            return Ok(existing_node_id);
        }
        if let Some(type_node_id) = type_node_id {
            self.check_contains(calque_node_id, type_node_id, None)?;
        }
        let node_id = self.ids.next();
        self.memory.touch(node_id);
        self.declare(node_id, NOTION)?;
        self.symbols.denote_scoped(self.lang, text, calque_node_id, node_id)?;
        self.link_fact(node_id, DANS, calque_node_id)?;
        if let Some(type_node_id) = type_node_id {
            self.link_fact(node_id, TYPE, type_node_id)?;
        }
        Ok(node_id)
    }

    /// denote_in_calque — À quoi ça sert : écrire « dans ce calque, ce nom désigne ce nœud » pour un nœud qui existe déjà (un second
    /// nom, un nom importé sous un autre nom : `from dates import est_date as ed`).
    /// Exemple : `denote_in_calque(calcul, "b_alias", b1)` ; `denote_in_calque(calcul, "b", b2)` rend `Err(Symbol(ScopeTaken { text:
    /// "b", calque: calcul, existing: b1 }))` ; le même nom vers le même nœud ne change rien.
    /// Ce qu'elle fait : `check_calque` ; le nœud doit exister ; `Symbols::denote_scoped` dans la langue des textes.
    pub fn denote_in_calque(&mut self, calque_node_id: NodeId, text: &str, node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_calque(calque_node_id)?;
        if !self.memory.exists(node_id) {
            return Err(MemoryError::NENode.into());
        }
        self.symbols.denote_scoped(self.lang, text, calque_node_id, node_id)?;
        Ok(())
    }

    /// import_calque — À quoi ça sert : `from dates import …` : le calque voit aussi les noms de la portée propre de l'importé, après
    /// les siens et avant ceux de son parent.
    /// Exemple : `import_calque(vers, dates)` : `resolve_name("est_date", ecrire_operation)` rend `est_date`. Refus : un des deux qui
    /// n'est pas un calque (`NotACalque`), un calque qui s'importe lui-même (`Memory(Reflexive)`).
    /// Ce qu'elle fait : `check_calque` des deux ; `link_fact(calque, IMPORTE, importé)`.
    pub fn import_calque(&mut self, calque_node_id: NodeId, imported_calque_node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_calque(calque_node_id)?;
        self.check_calque(imported_calque_node_id)?;
        self.link_fact(calque_node_id, IMPORTE, imported_calque_node_id)
    }

    /// resolve_name_in — À quoi ça sert : la portée lexicale dans une langue nommée : le nœud qu'un nom désigne, vu depuis un calque.
    /// Exemple : `resolve_name_in("en", "b", calcul)` rend `Ok(Some(#7001))` ; `resolve_name_in("vocabulaire", "valeur", schéma:python)`
    /// rend la `valeur` de Python (pas 4) ; une langue inconnue rend `Ok(None)`, sans la créer ; `resolve_name_in("vocabulaire",
    /// "paramètre", schéma:python)`, où le nom est un type ET un rôle, rend `Err(AmbiguousName { … })` (D76 : `resolve_name_as` dit la
    /// nature).
    /// Ce qu'elle fait : la langue (rien si elle est inconnue) ; l'étiquette (rien si elle manque) ; `resolve_scoped` avec la portée de
    /// `Symbols` (tous les candidats de chaque étage) et les règles de portée du schéma (D75) ; si aucun étage ne connaît le nom et
    /// qu'aucune règle `puis` n'a fermé la recherche, la base (`id_in`).
    pub fn resolve_name_in(&self, lang_name: &str, text: &str, from_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else { return Ok(None) };
        self.resolve_name_lang(lang_id, text, from_node_id, None)
    }

    /// resolve_name_as — À quoi ça sert (D76) : la portée lexicale en disant la nature cherchée : dans `schéma:python`, « paramètre »
    /// nomme un type et un rôle ; la cible d'un `type→` cherche un type, une partie d'un composé cherche un rôle.
    /// Exemple : `resolve_name_as("vocabulaire", "paramètre", python, TYPE)` rend le type, `…, ROLE)` le rôle ; un nom sans nœud de
    /// cette nature à un étage passe à l'étage suivant.
    /// Ce qu'elle fait : `resolve_scoped` où chaque étage ne garde que les candidats qui ont `est→ nature` ; puis la base (`id_in`),
    /// gardée si elle a cette nature.
    pub fn resolve_name_as(&self, lang_name: &str, text: &str, from_node_id: NodeId, nature_node_id: NodeId) -> Option<NodeId> {
        let lang_id = self.symbols.lang_id(lang_name)?;
        self.resolve_name_lang(lang_id, text, from_node_id, Some(nature_node_id)).ok().flatten()
    }

    /// resolve_name_lang — Ce qu'elle fait : `resolve_name_in` avec la langue déjà en numéro (les schémas résolvent dans le
    /// vocabulaire, `VOCABULARY`), la nature cherchée en option : chaque étage lit `scoped_candidates`, filtrés par la nature si elle est
    /// donnée ; des homonymes restants rendent `AmbiguousName` (jamais un choix muet).
    pub(crate) fn resolve_name_lang(&self, lang_id: LangId, text: &str, from_node_id: NodeId, nature_node_id: Option<NodeId>) -> Result<Option<NodeId>, TakalayaError> {
        let Some(label_id) = self.symbols.label_of(lang_id, text) else { return Ok(None) };
        let lookup = |calque_node_id: NodeId| -> Lookup {
            let mut candidates = self.symbols.scoped_candidates(lang_id, label_id, calque_node_id);
            if let Some(nature_node_id) = nature_node_id {
                candidates.retain(|&node_id| has_nature_edge(&self.memory, node_id, nature_node_id));
            }
            Lookup::from_candidates(candidates)
        };
        match resolve_scoped(&self.memory, &self.cached_resolver(), from_node_id, &lookup) {
            Scoped::Found(node_id) => Ok(Some(node_id)),
            Scoped::Closed => Ok(None),
            Scoped::Open => Ok(self
                .symbols
                .id_in(lang_id, text)
                .filter(|&node_id| nature_node_id.is_none_or(|nature_node_id| has_nature_edge(&self.memory, node_id, nature_node_id)))),
            Scoped::Ambiguous { calque, candidates } => Err(TakalayaError::AmbiguousName { text: text.to_string(), calque, candidates }),
        }
    }

    /// resolve_name — À quoi ça sert : `resolve_name_in` dans la langue des textes. Le nom n'est pas `resolve` : `resolve(id)` est
    /// l'alias du jour (D49), que Cortex appelle déjà.
    /// Exemple : `resolve_name("FORME_DATE", est_date)` rend la constante de `dates.py` ; `resolve_name("inconnu", est_date)` rend rien.
    /// Ce qu'elle fait : `resolve_name_lang(self.lang, …)`. Un homonyme de portée ne s'écrit que dans la table du vocabulaire (D76 :
    /// `declare_type`, `declare_role`) : dans la langue des textes, la recherche ne peut pas être ambiguë.
    pub fn resolve_name(&self, text: &str, from_node_id: NodeId) -> Option<NodeId> {
        self.resolve_name_lang(self.lang, text, from_node_id, None)
            .expect("D76 : les homonymes de portée ne s'écrivent que dans la table du vocabulaire, jamais dans la langue des textes")
    }

    /// scope_names — Ce qu'elle fait (D142) : les (nom, nœud) de la portée propre d'un calque dans la langue des textes, lus dans l'index
    /// `scoped_by_calque`.
    pub(crate) fn scope_names(&self, calque_node_id: NodeId) -> Vec<(String, NodeId)> {
        self.symbols
            .scoped_in_calque(calque_node_id)
            .iter()
            .filter(|&&(lang_id, _, _)| lang_id == self.lang)
            .map(|&(lang_id, label_id, node_id)| (self.symbols.label_text(lang_id, label_id).to_string(), node_id))
            .collect()
    }

    /// visible_names — À quoi ça sert (D142) : les noms visibles depuis un nœud, en une lecture, dans l'ordre de `resolve_name` (le plus
    /// proche d'abord, l'ombre comprise), avec le nœud et le calque de chacun ; `excluded` : des sous-arbres ignorés (D146).
    /// Exemple : `visible_names(getLogger, &[])` rend `[("name", paramètre, getLogger), ("logger", cible, log.py), ("getLogger", fonction,
    /// log.py), …]` ; pour chaque (nom, nœud, _) rendu, `resolve_name(nom, getLogger) == Some(nœud)` (T11.74).
    /// Ce qu'elle fait : `calque::visible_names` sur la base, avec le cache des règles et `scope_names`.
    pub fn visible_names(&self, from_node_id: NodeId, excluded: &[NodeId]) -> Vec<VisibleName> {
        let resolver = self.cached_resolver();
        visible_names(&self.memory, &resolver, from_node_id, excluded, &|calque_node_id| self.scope_names(calque_node_id))
    }

    /// denotations_in — À quoi ça sert : toutes les dénotations de portée d'un nom, tous calques, dans une langue nommée : la forme « par
    /// étiquettes » de `matching_any` (V3 F2 : « affecter{cible: «b»} » retrouve les deux `b`).
    /// Exemple : `denotations_in("en", "b")` rend `[(calcul, #7001), (double, #7002)]`.
    /// Ce qu'elle fait : la langue et l'étiquette (liste vide si l'une manque) ; `Symbols::scoped_of`, triée par (calque, nœud).
    pub fn denotations_in(&self, lang_name: &str, text: &str) -> Vec<(NodeId, NodeId)> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else { return Vec::new() };
        let Some(label_id) = self.symbols.label_of(lang_id, text) else { return Vec::new() };
        let mut entries = self.symbols.scoped_of(lang_id, label_id).to_vec();
        entries.sort_unstable();
        entries
    }

    /// denotations — Exemple : `denotations("b")` rend `[(calcul, #7001), (double, #7002)]`. Ce qu'elle fait : `denotations_in` dans
    /// la langue des textes.
    pub fn denotations(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        self.denotations_in(self.text_lang(), text)
    }

    // ════ pas 3 : le rang (F5, D66) ════

    /// ranked_role — À quoi ça sert : le rôle d'une partie ORDONNÉE : `argument#2` pour le deuxième argument d'un appel. Le squelette
    /// reste trié (le hash-consing ne change pas) : l'ordre est dans les clés, donc `f(a, b)` et `f(b, a)` sont deux composés.
    /// Exemple : `ranked_role(argument, 2)` rend `argument#2`, créé au premier appel, le même ensuite ; `name` rend « argument#2 »,
    /// `numeric` rend 2,0, `general_role` rend `argument`. Refus : un rôle inexistant (`Memory(NENode)`).
    /// Ce qu'elle fait : 1. le rôle général (`general_role` : `ranked_role(argument#1, 2)` donne aussi `argument#2`) ; 2. parmi ses
    /// rangs, celui dont la valeur est ce rang, s'il existe ; 3. sinon : le nom « général#rang » (refusé, `ScopeTaken`, si un autre
    /// RÔLE le porte déjà dans le schéma ; partagé, en homonyme, avec un type de ce nom — D76) ; un id neuf, `touch` ; le nom dans
    /// la portée du schéma du rôle (le calque qui le contient, pas 4) avec `dans→ schéma`, ou dans le vocabulaire s'il n'en a pas ;
    /// natures `notion` et `rôle` ; `rang→ général` ; la valeur du rang dans la colonne des nombres.
    pub fn ranked_role(&mut self, role_node_id: NodeId, rank: u32) -> Result<NodeId, TakalayaError> {
        if !self.memory.exists(role_node_id) {
            return Err(MemoryError::NENode.into());
        }
        let general_node_id = general_role(&self.memory, role_node_id);
        if let Some(existing_node_id) =
            ranks_of(&self.memory, general_node_id).into_iter().find(|&rank_node_id| self.memory.numeric(rank_node_id) == Some(rank as f64))
        {
            return Ok(existing_node_id);
        }
        let general_name = self.name(general_node_id).map(str::to_string).unwrap_or_else(|| format!("#{general_node_id}"));
        let rank_name = format!("{general_name}#{rank}");
        let schema_node_id = parent(&self.memory, general_node_id).filter(|&calque_node_id| is_calque(&self.memory, calque_node_id));
        if let Some(schema_node_id) = schema_node_id
            && let Some(label_id) = self.symbols.label_of(VOCABULARY, &rank_name)
            && let Some(existing) = self
                .symbols
                .scoped_candidates(VOCABULARY, label_id, schema_node_id)
                .into_iter()
                .find(|&node_id| has_nature_edge(&self.memory, node_id, ROLE))
        {
            // D76 : un RÔLE de ce nom (qui n'est pas ce rang) prend le nom ; un type de ce nom le partage (homonyme)
            return Err(SymbolError::ScopeTaken { text: rank_name, calque: schema_node_id, existing }.into());
        }
        let rank_node_id = self.ids.next();
        self.memory.touch(rank_node_id);
        match schema_node_id {
            Some(schema_node_id) => {
                self.symbols.denote_scoped_homonym(VOCABULARY, &rank_name, schema_node_id, rank_node_id)?;
                self.link_fact(rank_node_id, DANS, schema_node_id)?;
            }
            None => {
                self.symbols.bind(VOCABULARY, &rank_name, rank_node_id)?;
            }
        }
        self.declare(rank_node_id, NOTION)?;
        self.declare(rank_node_id, ROLE)?;
        self.link_fact(rank_node_id, RANG, general_node_id)?;
        self.memory.set_numeric(rank_node_id, rank as f64);
        Ok(rank_node_id)
    }

    /// general_role — Exemple : `general_role(argument#2)` rend `argument`. Ce qu'elle fait : `general_role(&self.memory, …)`.
    pub fn general_role(&self, role_node_id: NodeId) -> NodeId {
        general_role(&self.memory, role_node_id)
    }

    /// ranks_of — Exemple : `ranks_of(argument)` rend `[argument#1, argument#2]`. Ce qu'elle fait : `ranks_of(&self.memory, …)`, trié.
    pub fn ranks_of(&self, role_node_id: NodeId) -> Vec<NodeId> {
        let mut rank_node_ids = ranks_of(&self.memory, role_node_id);
        rank_node_ids.sort_unstable();
        rank_node_ids
    }

    /// matching_any — À quoi ça sert : la subsomption avec des alternatives (D66) : chaque partie demandée est (rôles, nœuds) — une
    /// seule paire doit tenir ; un rôle général vaut tous ses rangs ; plusieurs têtes possibles. C'est la forme « par étiquettes ».
    /// Exemple : `matching_any(&[affecter], &[(vec![cible], denotations("b") en nœuds), (vec![valeur], les fois trouvés)], &[])` rend
    /// les deux lignes `b = a * 2` de T11.7 ; sans tête (`&[]`), toute tête convient.
    /// Ce qu'elle fait : les contraintes : les têtes en (structure, [kind], têtes) si la liste n'est pas vide ; chaque partie en
    /// (structure, ses rôles et leurs rangs, ses nœuds) ; les interdits développés (`expand_forbidden`) ; `matching_any` sur la base ;
    /// triés par compte décroissant (comme `matching`).
    pub fn matching_any(&self, head_node_ids: &[NodeId], parts: &[(Vec<NodeId>, Vec<NodeId>)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        let structure_family = self.families().structure;
        let mut constraints: Vec<(u8, Vec<NodeId>, Vec<NodeId>)> = Vec::new();
        if !head_node_ids.is_empty() {
            constraints.push((structure_family, vec![KIND], head_node_ids.to_vec()));
        }
        for (role_node_ids, node_ids) in parts {
            let expanded_role_node_ids: Vec<NodeId> = role_node_ids.iter().flat_map(|&role_node_id| with_ranks(&self.memory, role_node_id)).collect();
            constraints.push((structure_family, expanded_role_node_ids, node_ids.clone()));
        }
        let mut results = matching_any(&self.memory, &constraints, &expand_forbidden(&self.memory, forbidden));
        results.sort_by_key(|&compound_node_id| std::cmp::Reverse(self.memory.compound_count(compound_node_id).unwrap_or(0)));
        results
    }

    // ════ F9 : les comptes par sous-arbre (D72) ════

    /// subtree_weight — À quoi ça sert : le compte d'un lien du profil dans un sous-arbre : « combien de fois les articles de ce corpus
    /// ont-ils dit que le chat court ? ». La base reste la somme de tout (`weight`).
    /// Exemple : deux articles A et B qui ont chacun `courir{agent: chat}` : `subtree_weight(K, chat, agent, courir)` rend `Some(2)`,
    /// `subtree_weight(A, …)` rend `Some(1)` ; un lien que le sous-arbre ne dit pas rend rien.
    /// Ce qu'elle fait : si la nuit a rangé le compte de ce calque (`subtree_counts`, les calques racines), la recherche binaire de
    /// (source, (famille comptée, rôle, cible)) dans sa liste triée ; sinon `subtree_profile` à la lecture.
    pub fn subtree_weight(&self, calque_node_id: NodeId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        if let Some(cached) = self.memory.subtree_counts.get(&calque_node_id) {
            let key = crate::memory::Key::new(self.families().stats, role_node_id, target_node_id);
            return cached
                .binary_search_by(|&(cached_source_node_id, cached_key, _)| (cached_source_node_id, cached_key).cmp(&(source_node_id, key)))
                .ok()
                .map(|index| cached[index].2);
        }
        subtree_profile(&self.memory, calque_node_id).get(&(source_node_id, role_node_id, target_node_id)).copied()
    }

    /// compute_subtree_counts — À quoi ça sert : ce que la nuit fait pour F9 (D72) : ranger le profil de chaque calque RACINE (un
    /// corpus, un projet), pour ne pas sommer 6,4 M articles à chaque lecture. Un calque non racine se calcule à la lecture.
    /// Exemple : après `compute_subtree_counts()`, `subtree_weight(K, chat, agent, courir)` lit 2 dans la liste rangée ; un article
    /// ajouté ensuite n'y est qu'à la nuit suivante (comme le PMI, D38). Rend le nombre de calques rangés.
    /// Ce qu'elle fait : vide le cache ; les calques (les sources (nature, est, calque)) sans parent ; pour chacun, `subtree_profile` ;
    /// s'il n'est pas vide, la liste (source, clé, compte) triée, rangée sous le calque.
    pub fn compute_subtree_counts(&mut self) -> usize {
        self.memory.subtree_counts.clear();
        let stats_family = self.families().stats;
        let nature_family = self.families().nature;
        let roots: Vec<NodeId> =
            self.memory.sources(CALQUE, nature_family, EST).into_iter().filter(|&calque_node_id| parent(&self.memory, calque_node_id).is_none()).collect();
        for root_node_id in roots {
            let profile = subtree_profile(&self.memory, root_node_id);
            if profile.is_empty() {
                continue;
            }
            let mut entries: Vec<(NodeId, crate::memory::Key, Count)> = profile
                .into_iter()
                .map(|((source_node_id, role_node_id, target_node_id), count)| {
                    (source_node_id, crate::memory::Key::new(stats_family, role_node_id, target_node_id), count)
                })
                .collect();
            entries.sort_unstable_by_key(|&(source_node_id, key, _)| (source_node_id, key));
            self.memory.subtree_counts.insert(root_node_id, entries);
        }
        self.memory.subtree_counts.len()
    }
}

//! Ce que le raisonneur lit (étape 5), à travers un trait : `walk.rs` ne sait pas s'il lit la base (`Memory`) ou une vue à
//! calques (`View`). `step(&memory, …)` et `step(&view, …)` sont le même code.
//!
//! Étape 8 : la mémoire courte comme PILES DE DELTAS sur une base gelée. Un `Layer` = deux mémoires creuses (`adds` s'additionne,
//! `sets` masque le dessous) ; `freeze` consomme le calque (après, écrire ne compile plus) ; une `View` = la base partagée, des
//! calques gelés, au plus un calque ouvert, et la lecture est un PLI (`fold_out`) : sommer les `adds` en descendant, s'arrêter au
//! premier `sets`. La consolidation rejoue les calques dans une base neuve, hash-consing compris (D39, D40, D52).
use crate::ids::IdSpace;
use crate::memory::{Adj, Families, Key, Layout, Memory, MemoryError, Skeleton};
use crate::{Count, NodeId};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// Les bornes d'une plage qui couvre toute une table (D96) : de (famille 0, rôle 0) à (famille 255, rôle maximal).
const ALL_FAMROLES: ((u8, NodeId), (u8, NodeId)) = ((0, 0), (u8::MAX, NodeId::MAX));

/// slice_bounds — Ce qu'elle fait : les bornes de la plage d'une seule tranche (famille, rôle).
fn slice_bounds(family: u8, role_node_id: NodeId) -> ((u8, NodeId), (u8, NodeId)) {
    ((family, role_node_id), (family, role_node_id))
}

/// family_bounds — Ce qu'elle fait : les bornes de la plage d'une famille entière.
fn family_bounds(family: u8) -> ((u8, NodeId), (u8, NodeId)) {
    ((family, 0), (family, NodeId::MAX))
}

/// Ce que le raisonneur lit — `Memory` et `View` l'implémentent ; `walk.rs` accepte les deux. Toutes les lectures portent sur la
/// famille comptée de la base lue, que `layout()` désigne (D58). Quatre méthodes ont un corps par défaut : `View` n'a pas à les écrire.
pub trait Read {
    /// layout — À quoi ça sert : la disposition de la base lue, pour que le raisonneur trouve ses familles (D58).
    /// Exemple : `layout().families.structure` vaut 0 dans les bases de test. Ce qu'elle fait : à fournir par chaque implémentation.
    fn layout(&self) -> Layout;

    /// links_typed — À quoi ça sert : les liens comptés d'un nœud, avec leur rôle : ce que `Follow` suit.
    /// Exemple : `links_typed(cat)` contient `(assoc, fur, 5)` et `(agent, hunt, 6)`. Ce qu'elle fait : à fournir.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;

    /// links — À quoi ça sert : les cibles d'un seul rôle. Exemple : `links(cat, agent)` rend `[(hunt, 6)]`.
    /// Ce qu'elle fait, par défaut : filtre `links_typed` sur le rôle demandé et garde (cible, compte).
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.links_typed(source_node_id)
            .into_iter()
            .filter(|&(link_role_node_id, _, _)| link_role_node_id == role_node_id)
            .map(|(_, target_node_id, count)| (target_node_id, count))
            .collect()
    }

    /// out_count — À quoi ça sert : la masse sortante d'un nœud, ce par quoi `Diffuse` divise. Exemple : `out_count(lynx)` vaut 11.
    /// Ce qu'elle fait, par défaut : somme les comptes de `links_typed`.
    fn out_count(&self, source_node_id: NodeId) -> Count {
        self.links_typed(source_node_id).iter().map(|&(_, _, count)| count).sum()
    }

    /// closests — À quoi ça sert : les nœuds qui partagent ses voisins dans le même rôle (D21), avec leur score : ce que `Closest`
    /// lit. Exemple : `closests(lynx)` contient `(cat, 3.42)` et `(wolf, 3.14)`. Ce qu'elle fait : à fournir.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;

    /// closests_top — À quoi ça sert (D95) : les `k` premiers de `closests` dans l'ordre de présentation (score décroissant, puis id) :
    /// ce que `Closest(k)` garde. Exemple : `closests_top(lynx, 1)` rend `[(cat, 3.42)]`.
    /// Ce qu'elle fait, par défaut : `top_ranked(closests(…), k, by_score_then_id)` ; la base et l'archive ne construisent pas la liste.
    fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        crate::memory::top_ranked(self.closests(source_node_id), k, crate::memory::by_score_then_id)
    }

    /// motif_confidence — À quoi ça sert : la confiance d'une suite de rôles, appliquée à chaque pas (D24). Exemple : 1,0 pour un
    /// motif inconnu ; 0,8 après `set_motif(&[≈, agent], None, 0.8)`. Ce qu'elle fait : à fournir.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32;

    /// head — À quoi ça sert : la tête d'un composé. Exemple : `head(e)` rend `Some(hunt)`. Ce qu'elle fait : à fournir.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;

    /// parts — À quoi ça sert : les (rôle, partie) d'un composé, sans la tête. Exemple : `parts(e)` rend `[(agent, cat), (patient,
    /// mouse)]`. Ce qu'elle fait : à fournir.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;

    /// part — À quoi ça sert : la partie d'un rôle. Exemple : `part(e, agent)` rend `Some(cat)`.
    /// Ce qu'elle fait, par défaut : cherche dans `parts` la première paire de ce rôle et rend sa partie.
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.parts(compound_node_id)
            .into_iter()
            .find(|&(part_role_node_id, _)| part_role_node_id == role_node_id)
            .map(|(_, part_node_id)| part_node_id)
    }

    /// compound_count — À quoi ça sert : combien de fois un composé a été lu. Exemple : `compound_count(e)` rend `Some(6)`.
    /// Ce qu'elle fait : à fournir.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;

    /// numeric — À quoi ça sert : la valeur d'une notion-nombre (étape 4), pour `compare`. Exemple : `numeric(n20)` rend `Some(20.0)`.
    /// Ce qu'elle fait : à fournir.
    fn numeric(&self, node_id: NodeId) -> Option<f64>;

    /// derived — À quoi ça sert : les arêtes écrites par la nuit (≈, exception), avec leur compte en millièmes de confiance.
    /// Exemple : après `link_derived(renard, ≈, chat, 0.82)`, `derived(renard, ≈)` rend `[(chat, 820)]`. Ce qu'elle fait : à fournir.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;

    /// occurrences — À quoi ça sert : les composés où ce nœud tient ce rôle. Exemple : `occurrences(cat, agent)` rend `[e]`.
    /// Ce qu'elle fait : à fournir.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;

    /// matching — À quoi ça sert : la subsomption, sur des contraintes (famille, rôle, nœud). Exemple : `matching(&[(0, kind, hunt),
    /// (0, agent, cat)], &[])` rend `[e]`. Ce qu'elle fait : à fournir.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;

    /// is_compound — À quoi ça sert : « est-ce un composé ? ». Exemple : `is_compound(e)` est vrai, `is_compound(cat)` faux.
    /// Ce qu'elle fait, par défaut : vrai si `head` rend quelque chose.
    fn is_compound(&self, node_id: NodeId) -> bool {
        self.head(node_id).is_some()
    }

    /// links_of_family — À quoi ça sert (étape 11) : les cibles d'un rôle dans une famille QUELCONQUE, pour lire l'arbre des calques
    /// et les règles des schémas (famille nature) à travers la base, une vue, une version ou l'archive (`calque.rs`, `schema.rs`).
    /// Exemple : `links_of_family(est_date, nature, DANS)` rend `[(dates, 1)]`. Ce qu'elle fait : à fournir.
    fn links_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)>;

    /// sources_of_family — À quoi ça sert (étape 11) : le miroir : qui pointe vers ce nœud par ce rôle dans cette famille.
    /// Exemple : `sources_of_family(dates, nature, DANS)` rend `[est_date, autre]` (l'ordre des ids). Ce qu'elle fait : à fournir.
    fn sources_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId>;

    /// edges_out — À quoi ça sert (D148) : TOUTES les arêtes sortantes d'un nœud, toutes familles, dans l'ordre des clés (famille, rôle,
    /// cible) : la matière du voisinage par lots. Exemple : pour `e = build{agent: army, patient: dam}` : `[(structure, kind, build, 3),
    /// (structure, agent, army, 3), (structure, patient, dam, 3), (structure, dans, calque, 3)]`. Ce qu'elle fait : la table sortante
    /// entière, en (famille, rôle, cible, compte).
    fn edges_out(&self, source_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)>;

    /// edges_in — À quoi ça sert (D148) : toutes les arêtes entrantes d'un nœud (le miroir), toutes familles, dans l'ordre des clés
    /// (famille, rôle, source). Exemple : pour `army` : `[(structure, agent, e, 3), (stats, agent, …)]`. Ce qu'elle fait : la table
    /// entrante entière, en (famille, rôle, source, compte).
    fn edges_in(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)>;

    /// exists — À quoi ça sert (D150) : « ce nœud existe-t-il ? » à travers n'importe quel lecteur, pour écrire une ligne vide (drapeau
    /// `exists` à 0) plutôt qu'une ligne fausse. Exemple : `exists(army)` vrai ; `exists(999_999)` faux.
    /// Ce qu'elle fait, par défaut : vrai s'il a une arête sortante ou entrante ; la base, le pli et l'archive consultent leur table de nœuds.
    fn exists(&self, node_id: NodeId) -> bool {
        !self.edges_out(node_id).is_empty() || self.in_degree(node_id) > 0
    }

    /// in_degree — À quoi ça sert (D150) : le nombre d'entrées de la table entrante d'un nœud (toutes familles, comptes compris : un composé
    /// retiré y reste), SANS la parcourir : un natif comme `len` en a des dizaines de milliers.
    /// Exemple : `in_degree(f)` vaut 5 pour `f` avec quatre appels et une occurrence ancrée. Ce qu'elle fait, par défaut : `edges_in(…).len()` ;
    /// la base et l'archive lisent la longueur de la table.
    fn in_degree(&self, target_node_id: NodeId) -> usize {
        self.edges_in(target_node_id).len()
    }

    /// edges_in_visit — À quoi ça sert (D153) : la table entrante parcourue par rappel, dans l'ordre des clés, arrêtée dès que le rappel
    /// rend faux : les k premières entrantes d'un natif sans construire les 14 millions d'arêtes.
    /// Exemple : `edges_in_visit(len, &mut |_, _, _, _| { seen += 1; seen < 10 })` lit dix entrées. Ce qu'elle fait, par défaut : `edges_in`
    /// puis la boucle ; la base et l'archive parcourent la table en place.
    fn edges_in_visit(&self, target_node_id: NodeId, visit: &mut dyn FnMut(u8, NodeId, NodeId, Count) -> bool) {
        for (family, role_node_id, source_node_id, count) in self.edges_in(target_node_id) {
            if !visit(family, role_node_id, source_node_id, count) {
                return;
            }
        }
    }

    /// in_slices — À quoi ça sert (D150, D153) : les tranches (famille, rôle) de la table entrante avec le nombre d'entrées de chacune,
    /// dans l'ordre des clés : le résumé d'une table de 14 millions d'entrées en quelques lignes (le parent d'une partie se cherche tranche par
    /// tranche ; le compte total des entrantes d'une famille se lit sans parcourir).
    /// Exemple : pour `f` : `[(structure, dans, 1), (structure, fonction, 4), (stats, référence, 2)]`. Ce qu'elle fait, par défaut : `edges_in`
    /// regroupée ; l'archive saute de tranche en tranche par recherche dichotomique.
    fn in_slices(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, usize)> {
        let mut slices: Vec<(u8, NodeId, usize)> = Vec::new();
        for (family, role_node_id, _, _) in self.edges_in(target_node_id) {
            match slices.last_mut() {
                Some((last_family, last_role_node_id, size)) if *last_family == family && *last_role_node_id == role_node_id => *size += 1,
                _ => slices.push((family, role_node_id, 1)),
            }
        }
        slices
    }

    /// span — À quoi ça sert (D152) : l'étendue d'un nœud dans son fichier, à travers n'importe quel lecteur (le pli lit celles de sa
    /// base : une version n'écrit pas d'étendue) : le raccourci de `Subtree::contains` (un nœud dont l'étendue est dans le fichier du calque
    /// est dedans sans remonter les calques). Exemple : `span(littéral)` rend `Some((dates, 13, 35))`. Ce qu'elle fait, par défaut : rien.
    fn span(&self, _node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        None
    }

    /// first_source_of_family — À quoi ça sert (D150) : la première source d'une tranche entrante (famille, rôle), sans construire la liste :
    /// le parent de structure d'une partie (`affectation →cible#1→ nom` : la source de la tranche (structure, cible#1) de `nom`).
    /// Exemple : `first_source_of_family(army, structure, agent)` rend `Some(e)`. Ce qu'elle fait, par défaut : `sources_of_family(…).first()`.
    fn first_source_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.sources_of_family(target_node_id, family, role_node_id).first().copied()
    }

    /// has_edge — À quoi ça sert (D79) : « cette arête existe-t-elle ? », sans construire de liste : la question que posent les
    /// règles à chaque écriture (`est→ calque`, la partie `sorte` d'une règle).
    /// Exemple : `has_edge(fonction, nature, EST, CALQUE)` vrai ; `has_edge(army, nature, EST, CALQUE)` faux.
    /// Ce qu'elle fait, par défaut : cherche la cible parmi `links_of_family` ; la base lit la clé directement.
    fn has_edge(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        self.links_of_family(source_node_id, family, role_node_id).iter().any(|&(node_id, _)| node_id == target_node_id)
    }

    /// first_link_of_family — À quoi ça sert : la première cible d'une tranche, sans construire de liste : le rôle général d'un rang
    /// (`rang→`), lu à chaque écriture (les valeurs fermées, D82).
    /// Exemple : `first_link_of_family(argument#2, nature, RANG)` rend `Some(argument)` ; pour `agent`, rien.
    /// Ce qu'elle fait, par défaut : la première de `links_of_family` ; la base lit la tranche directement.
    fn first_link_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.links_of_family(source_node_id, family, role_node_id).first().map(|&(node_id, _)| node_id)
    }

    /// offices_of — À quoi ça sert (D83, D86) : qui joue tel office, (règle, rôle, valeur) par id de règle : ce que la nuit, `fill` et
    /// `compare` lisent à chaque appel.
    /// Exemple : `offices_of(OFFICE_NEGATION)` rend `[(r, polarité, Some(non))]`. Ce qu'elle fait, par défaut : `schema::offices_uncached`
    /// (une version, l'archive) ; la base le garde dans son cache de lecture, vidé à toute écriture d'une règle.
    fn offices_of(&self, office_node_id: NodeId) -> Arc<Vec<(NodeId, NodeId, Option<NodeId>)>> {
        Arc::new(crate::schema::offices_uncached(self, office_node_id))
    }

    /// office_table — À quoi ça sert (D83, D86) : les six offices d'un coup (la négation, l'hyperonyme, les trois rôles d'une
    /// comparaison, la mesure) : `compare` et `fill` les lisent à chaque appel, une seule lecture du cache au lieu de six.
    /// Exemple : `office_table().hyperonym` rend `[is_a]` dans une base de prose. Ce qu'elle fait, par défaut : `OfficeTable::read` ;
    /// la base la garde dans son cache de lecture.
    fn office_table(&self) -> Arc<crate::schema::OfficeTable> {
        Arc::new(crate::schema::OfficeTable::read(self))
    }
}

/// La base elle-même : chaque méthode appelle la méthode de `Memory` du même nom, sur la famille que la base déclare
/// (`self.layout.families.stats`, ou `.derived`), jamais un numéro. On redéfinit aussi les quatre méthodes par défaut : les versions de
/// `Memory` lisent une tranche au lieu de filtrer une liste. L'écriture `Memory::links(self, …)` est obligatoire : `self.links(…)`
/// appellerait la méthode du trait, qui porte le même nom, et l'appel tournerait en rond.
/// Ce qu'un PLI lit de sa base (D149) : les cinq accès bruts que `Fold` faisait sur `&Memory` et qu'une archive mappée sait rendre aussi,
/// depuis ses tables archivées. Une version posée sur une `Archive` est un `Fold<'_, ArchivedView>` : le même code de pli que sur la base
/// chargée, la base lue dans le fichier.
pub trait FoldBase: Read {
    /// base_exists — Ce qu'elle fait : vrai si le nœud existe dans la base.
    fn base_exists(&self, node_id: NodeId) -> bool;
    /// base_find — Ce qu'elle fait : le composé de ce squelette dans la base (le hash-consing), ou rien.
    fn base_find(&self, skeleton: &Skeleton) -> Option<NodeId>;
    /// base_out_get — Ce qu'elle fait : le compte d'une arête sortante de la base, ou rien.
    fn base_out_get(&self, source_node_id: NodeId, key: Key) -> Option<Count>;
    /// base_out_range — Ce qu'elle fait : parcourt la plage (famille, rôle) de `low` à `high` incluses de la table sortante du nœud, dans
    /// l'ordre des clés, en appelant `visit(clé, compte)` ; rien si le nœud n'existe pas.
    fn base_out_range(&self, source_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count));
    /// base_in_range — Ce qu'elle fait : la même plage de la table entrante (le miroir : des comptes).
    fn base_in_range(&self, target_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count));
}

impl FoldBase for Memory {
    fn base_exists(&self, node_id: NodeId) -> bool {
        Memory::exists(self, node_id)
    }
    fn base_find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        Memory::find(self, skeleton)
    }
    fn base_out_get(&self, source_node_id: NodeId, key: Key) -> Option<Count> {
        self.out(source_node_id).and_then(|adjacency| adjacency.get(key)).map(|edge| edge.count)
    }
    fn base_out_range(&self, source_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count)) {
        if let Some(adjacency) = self.out(source_node_id) {
            for (key, edge) in adjacency.famrole_range(low, high) {
                visit(*key, edge.count);
            }
        }
    }
    fn base_in_range(&self, target_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count)) {
        if let Some(adjacency) = self.r#in(target_node_id) {
            for (key, &count) in adjacency.famrole_range(low, high) {
                visit(*key, count);
            }
        }
    }
}

impl Read for Memory {
    fn layout(&self) -> Layout {
        Memory::layout(self)
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        Memory::links_typed(self, source_node_id, self.layout.families.stats)
    }
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        Memory::links(self, source_node_id, self.layout.families.stats, role_node_id)
    }
    fn out_count(&self, source_node_id: NodeId) -> Count {
        Memory::out_count(self, source_node_id, self.layout.families.stats)
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        Memory::closests(self, source_node_id)
    }
    fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        Memory::closests_top(self, source_node_id, k)
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        Memory::motif_confidence(self, role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        Memory::head(self, compound_node_id)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        Memory::parts(self, compound_node_id)
    }
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        Memory::part(self, compound_node_id, role_node_id)
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        Memory::compound_count(self, compound_node_id)
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        Memory::numeric(self, node_id)
    }
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        Memory::links(self, source_node_id, self.layout.families.derived, role_node_id)
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        Memory::occurrences(self, part_node_id, role_node_id)
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        Memory::matching(self, constraints, forbidden)
    }
    fn is_compound(&self, node_id: NodeId) -> bool {
        Memory::is_compound(self, node_id)
    }
    fn links_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        Memory::links(self, source_node_id, family, role_node_id)
    }
    fn sources_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        Memory::sources(self, target_node_id, family, role_node_id)
    }
    fn edges_out(&self, source_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.out(source_node_id).map(|adjacency| adjacency.iter().map(|(key, edge)| (key.family(), key.role(), key.node, edge.count)).collect()).unwrap_or_default()
    }
    fn edges_in(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.r#in(target_node_id).map(|adjacency| adjacency.iter().map(|(key, &count)| (key.family(), key.role(), key.node, count)).collect()).unwrap_or_default()
    }
    fn exists(&self, node_id: NodeId) -> bool {
        Memory::exists(self, node_id)
    }
    fn in_degree(&self, target_node_id: NodeId) -> usize {
        self.r#in(target_node_id).map(|adjacency| adjacency.len()).unwrap_or(0)
    }
    /// in_slices — Ce qu'elle fait (D155) : `Adj::slices` sur la table entrante : de tranche en tranche par recherche dichotomique, sans parcourir
    /// les 100 000 entrées d'un type de schéma (le défaut du trait les parcourait toutes : 4,4 ms pour 64 nœuds sur `code-cortex`).
    fn in_slices(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, usize)> {
        self.r#in(target_node_id).map(|adjacency| adjacency.slices().into_iter().map(|((family, role_node_id), size)| (family, role_node_id, size)).collect()).unwrap_or_default()
    }
    fn edges_in_visit(&self, target_node_id: NodeId, visit: &mut dyn FnMut(u8, NodeId, NodeId, Count) -> bool) {
        if let Some(adjacency) = self.r#in(target_node_id) {
            for (key, &count) in adjacency.iter() {
                if !visit(key.family(), key.role(), key.node, count) {
                    return;
                }
            }
        }
    }
    fn first_source_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.r#in(target_node_id)?.slice(Key::famrole(family, role_node_id)).next().map(|(key, _)| key.node)
    }
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        Memory::span(self, node_id)
    }
    fn has_edge(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        Memory::has(self, source_node_id, family, role_node_id, target_node_id)
    }
    fn offices_of(&self, office_node_id: NodeId) -> Arc<Vec<(NodeId, NodeId, Option<NodeId>)>> {
        self.cached(office_node_id, || crate::schema::offices_uncached(self, office_node_id))
    }
    fn first_link_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.out(source_node_id)?.slice(Key::famrole(family, role_node_id)).next().map(|(key, _)| key.node)
    }
    fn office_table(&self) -> Arc<crate::schema::OfficeTable> {
        self.cached_main(|| crate::schema::OfficeTable::read(self))
    }
}

// ═══════════════════════════════════════ étape 8 : les calques ═══════════════════════════════════════

/// Un calque : deux mémoires CREUSES de deltas. `adds` s'additionne au dessous ; `sets` masque le dessous.
#[derive(Clone)]
pub struct Layer {
    pub adds: Memory,
    pub sets: Memory,
}

impl Layer {
    /// new — À quoi ça sert : un calque vide : deux mémoires creuses (D52.1 : un tableau dense de 100 millions de cases pour 3
    /// nœuds touchés coûterait 6 Go).
    /// Exemple : `Layer::new(base.layout())` : `adds` et `sets` vides, de la disposition de la base (mêmes familles, D58).
    /// Ce qu'elle fait : rend `Layer { adds: Memory::sparse(layout), sets: Memory::sparse(layout) }`.
    pub fn new(layout: Layout) -> Layer {
        Layer { adds: Memory::sparse(layout), sets: Memory::sparse(layout) }
    }

    /// layout — À quoi ça sert : la disposition du calque, celle de la base qu'il recouvre.
    /// Exemple : `Layer::new(l).layout()` rend `l`.
    /// Ce qu'elle fait : rend `self.adds.layout()`.
    pub fn layout(&self) -> Layout {
        self.adds.layout()
    }

    /// is_empty — À quoi ça sert : « ce calque a-t-il reçu une écriture ? » : `commit` ne gèle pas un calque vide.
    /// Exemple : un calque neuf rend vrai ; après un `accumulate` sur la vue, faux.
    /// Ce qu'elle fait : vrai si `self.adds.edge_count()` et `self.sets.edge_count()` valent 0.
    pub fn is_empty(&self) -> bool {
        self.adds.edge_count() == 0 && self.sets.edge_count() == 0
    }
}

/// freeze — À quoi ça sert : geler. Après, personne ne peut écrire : c'est le type qui l'interdit, un `Arc<Layer>` ne donne jamais
/// de référence mutable.
/// Exemple : `let gelé = freeze(calque);` ; `calque` n'est plus utilisable (il a été déplacé) — T8.6 :
/// ```compile_fail
/// use takalaya::layer::{freeze, Layer};
/// use takalaya::memory::{Families, Layout};
/// let layout = Layout { families: Families { structure: 0, stats: 1, nature: 2, derived: 3 }, kind: 1, anchor: 11, occurrence: 14, rule: 18 };
/// let mut layer = Layer::new(layout);
/// let frozen = freeze(layer);
/// layer.adds.touch(5); // `layer` a été déplacé dans `freeze` : ne compile pas
/// ```
/// Ce qu'elle fait : rend `Arc::new(layer)`.
pub fn freeze(layer: Layer) -> Arc<Layer> {
    Arc::new(layer)
}

/// Le pli sur une base EMPRUNTÉE (étape 11) : la base et les calques d'une pile, du plus récent au plus ancien. C'est ce qu'une `View`
/// lit (sa base est un `Arc<Memory>`) et ce qu'une version de la façade lit (sa base est la `Memory` de la `Takalaya`, empruntée) :
/// un seul code pour les deux. Il implémente le trait `Read` : `walk.rs`, `calque.rs` et `schema.rs` le lisent comme la base.
pub struct Fold<'a, B: FoldBase + ?Sized = Memory> {
    pub base: &'a B,
    pub layers: Vec<&'a Layer>,
}

impl<'a, B: FoldBase + ?Sized> Fold<'a, B> {
    /// new — À quoi ça sert : le pli d'une pile : une base, des calques gelés (du plus ancien au plus récent), un ouvert éventuel.
    /// Exemple : `Fold::new(&base, &[v1, v2], Some(&v3))` lit `v3`, puis `v2`, puis `v1`, puis la base. D149 : la base est tout
    /// `FoldBase` — la `Memory` chargée (le défaut du type) ou une `ArchivedView`.
    /// Ce qu'elle fait : l'ouvert s'il existe, puis les gelés parcourus à l'envers, dans `layers`.
    pub fn new(base: &'a B, frozen: &'a [Arc<Layer>], open: Option<&'a Layer>) -> Fold<'a, B> {
        let mut layers: Vec<&'a Layer> = Vec::with_capacity(frozen.len() + 1);
        if let Some(open_layer) = open {
            layers.push(open_layer);
        }
        for frozen_layer in frozen.iter().rev() {
            layers.push(frozen_layer);
        }
        Fold { base, layers }
    }

    /// out_touched — À quoi ça sert (D155) : « un calque de la pile a-t-il écrit une arête SORTANTE de ce nœud ? » — faux pour presque tous
    /// les nœuds d'un calque de travail : leurs tables se lisent alors dans la base sans pli. Exemple : après `version_retire(appel_1)`,
    /// `out_touched(appel_1)` est vrai (son `kind` est à 0 dans `sets`), `out_touched(f)` faux. Ce qu'elle fait : `adds` ou `sets` d'un calque
    /// a une table sortante non vide pour ce nœud.
    pub fn out_touched(&self, node_id: NodeId) -> bool {
        self.layers.iter().any(|layer| layer.adds.out(node_id).is_some_and(|table| !table.is_empty()) || layer.sets.out(node_id).is_some_and(|table| !table.is_empty()))
    }

    /// in_touched — Ce qu'elle fait (D155) : le miroir de `out_touched` : un calque a écrit une arête ENTRANTE de ce nœud (un calque écrit
    /// toujours ses deux côtés : une note `note{cible: X}` dans la version touche la table entrante de `X`).
    pub fn in_touched(&self, node_id: NodeId) -> bool {
        self.layers.iter().any(|layer| layer.adds.r#in(node_id).is_some_and(|table| !table.is_empty()) || layer.sets.r#in(node_id).is_some_and(|table| !table.is_empty()))
    }

    /// exists — À quoi ça sert : « ce nœud existe-t-il quelque part dans la pile ? » : la vérification d'une écriture de version.
    /// Exemple : un nœud de la base, vrai ; un composé créé dans l'ouvert, vrai ; 999 999, faux.
    /// Ce qu'elle fait : vrai si la base l'a, ou les `adds` ou les `sets` d'un calque.
    pub fn exists(&self, node_id: NodeId) -> bool {
        self.base.base_exists(node_id) || self.layers.iter().any(|layer| layer.adds.exists(node_id) || layer.sets.exists(node_id))
    }

    /// families — À quoi ça sert : les numéros de famille de la base sous la vue (D58). Un calque a la disposition de la base
    /// qu'il recouvre : toutes les lectures et écritures de la vue y prennent leur famille.
    /// Exemple : une vue sur une base créée avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }` rend ces quatre
    /// numéros ; `weight` lit alors la famille 1.
    /// Ce qu'elle fait : rend `self.base.layout().families`.
    pub fn families(&self) -> Families {
        self.base.layout().families
    }

    /// fold_out — À quoi ça sert : le pli : la valeur d'une arête telle que ce contexte la voit, à travers toute la pile.
    /// Exemple : pour (guitare, assoc, corde) : v3 n'a rien ; v2 n'a rien ; v1 ajoute 3 ; la base a 12 400 : résultat 12 403.
    /// Pour luthier : v3 rien ; v2 remplace par 0 : on s'arrête là, résultat 0 ; le +2 de v1, en dessous, n'est jamais lu. Pour
    /// micro : v3 ajoute 1 ; plus rien en dessous, ni dans la base ; résultat 1, parce qu'un calque a créé l'arête.
    /// Ce qu'elle fait : un cumul `added` à 0 et un drapeau `found` à faux. Pour chaque calque du haut vers le bas : si son `adds`
    /// a l'arête, ajouter son compte au cumul et lever le drapeau ; si son `sets` a l'arête, rendre son compte plus le cumul, tout
    /// de suite. Après les calques, la base : si elle a l'arête, rendre son compte plus le cumul ; sinon rendre le cumul si le
    /// drapeau est levé, et rien sinon.
    pub fn fold_out(&self, source_node_id: NodeId, key: Key) -> Option<Count> {
        let mut added: Count = 0;
        let mut found = false;
        for layer in self.layers.iter() {
            if let Some(edge) = layer.adds.out(source_node_id).and_then(|adjacency| adjacency.get(key)) {
                added += edge.count;
                found = true;
            }
            if let Some(edge) = layer.sets.out(source_node_id).and_then(|adjacency| adjacency.get(key)) {
                return Some(edge.count + added);
            }
        }
        match self.base.base_out_get(source_node_id, key) {
            Some(count) => Some(count + added),
            None if found => Some(added),
            None => None,
        }
    }

    /// layer_keys — À quoi ça sert (D96) : les clés d'une plage que les CALQUES (pas la base) ont pour ce nœud : les seules dont la valeur
    /// pliée peut différer de celle de la base. Exemple : une vue dont l'unique calque ajoute `guitare →assoc→ micro` : pour guitare,
    /// `[(1, assoc, micro)]` ; pour `direct`, rien.
    /// Ce qu'elle fait : les clés de la plage dans la table (sortante ou entrante, selon `table`) du nœud, dans `adds` et `sets` de chaque
    /// calque ; triées, sans doublon.
    fn layer_keys<V: Copy + Default>(&self, node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), table: fn(&Memory, NodeId) -> Option<&Adj<V>>) -> Vec<Key> {
        let mut keys: Vec<Key> = Vec::new();
        for layer in self.layers.iter() {
            for delta_memory in [&layer.adds, &layer.sets] {
                if let Some(adjacency) = table(delta_memory, node_id) {
                    keys.extend(adjacency.famrole_range(low, high).map(|(key, _)| *key));
                }
            }
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// merge_with_base — À quoi ça sert (D96) : la table vue par le contexte sur une plage, par la FUSION de deux suites triées : la plage
    /// de la table de la base, et les clés que les calques y touchent. Avant D96 : l'union de toutes les clés dans une table de hachage,
    /// triée, puis un pli par clé — 61 ms pour les 152 728 arêtes entrantes de `direct` sous un calque d'une arête, contre 0,8 ms sur la base.
    /// Exemple : guitare, base (corde 12 400, luthier 2), calques (luthier à 0, micro +1) : corde vient de la base (12 400), luthier et micro
    /// du pli (0 : écarté, sauf en famille des structures ; 1).
    /// Ce qu'elle fait : `base_range` parcourt la plage de la base dans l'ordre (D149 : par rappel, `FoldBase::base_*_range`, sans copier la
    /// plage) ; avant chaque clé de la base, les clés des calques plus petites (leur valeur par `fold`) ; une clé de la base que les calques
    /// touchent aussi prend la valeur de `fold` ; une autre, la valeur de la base : le pli d'une clé qu'aucun calque n'a est la valeur de la
    /// base. Puis les clés des calques restantes. Une paire est gardée si son compte est positif ou si sa famille est celle des structures
    /// (la règle de `merged_out`). L'ordre rendu est celui des clés : le même qu'avant D96.
    fn merge_with_base(
        &self,
        layer_keys: Vec<Key>,
        base_count: impl Fn(Key, Count) -> Count,
        fold: impl Fn(Key) -> Option<Count>,
        base_range: impl FnOnce(&mut dyn FnMut(Key, Count)),
    ) -> Vec<(Key, Count)> {
        let structure_family = self.families().structure;
        let mut merged: Vec<(Key, Count)> = Vec::new();
        let keep = |merged: &mut Vec<(Key, Count)>, key: Key, count: Option<Count>| {
            if let Some(count) = count
                && (count > 0 || key.family() == structure_family)
            {
                merged.push((key, count));
            }
        };
        let mut layer_index = 0;
        base_range(&mut |base_key: Key, base_count_value: Count| {
            while layer_index < layer_keys.len() && layer_keys[layer_index] < base_key {
                keep(&mut merged, layer_keys[layer_index], fold(layer_keys[layer_index]));
                layer_index += 1;
            }
            if layer_index < layer_keys.len() && layer_keys[layer_index] == base_key {
                keep(&mut merged, base_key, fold(base_key));
                layer_index += 1;
            } else {
                keep(&mut merged, base_key, Some(base_count(base_key, base_count_value)));
            }
        });
        for &key in &layer_keys[layer_index..] {
            keep(&mut merged, key, fold(key));
        }
        merged
    }

    /// merged_out_range — À quoi ça sert (D96) : la table sortante vue par le contexte, sur une plage (famille, rôle) : une tranche, une
    /// famille, ou tout (`merged_out`). Exemple : `merged_out_range(e, (0, kind), (0, kind))` rend la tête de `e`, sans lire ses parties.
    /// Ce qu'elle fait : `merge_with_base` sur la plage de la table sortante de la base et les clés des calques ; le pli d'une clé
    /// touchée par `fold_out`.
    pub fn merged_out_range(&self, source_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId)) -> Vec<(Key, Count)> {
        let layer_keys = self.layer_keys(source_node_id, low, high, |memory, node_id| memory.out(node_id));
        self.merge_with_base(layer_keys, |_, count| count, |key| self.fold_out(source_node_id, key), |visit| self.base.base_out_range(source_node_id, low, high, visit))
    }

    /// merged_in_range — À quoi ça sert (D96) : la table entrante vue par le contexte, sur une plage, calculée côté source : le pli de
    /// l'arête inverse (`fold_out` sur la source). Exemple : `merged_in_range(direct, (0, kind), (0, kind))` rend les événements de
    /// `direct`, sans lire ses 94 000 autres arêtes.
    /// Ce qu'elle fait : `merge_with_base` sur la plage de la table entrante de la base et les clés des tables entrantes des calques. Une
    /// clé qu'aucun calque n'a prend le compte du miroir de la base : un calque écrit toujours ses deux côtés (`link`, `set`), donc si
    /// aucune table entrante d'un calque n'a la clé, aucune table sortante de calque n'a l'arête inverse, et la base garde ses deux côtés
    /// égaux — vérifié en debug, sur chaque clé, contre `fold_out`. Une clé touchée par un calque passe par `fold_out`.
    pub fn merged_in_range(&self, target_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId)) -> Vec<(Key, Count)> {
        let layer_keys = self.layer_keys(target_node_id, low, high, |memory, node_id| memory.r#in(node_id));
        self.merge_with_base(
            layer_keys,
            |key, mirror_count| {
                debug_assert_eq!(Some(mirror_count), self.fold_out(key.node, key.with_node(target_node_id)), "miroir de la base ≠ pli, {key:?}");
                mirror_count
            },
            |key| self.fold_out(key.node, key.with_node(target_node_id)),
            |visit| self.base.base_in_range(target_node_id, low, high, visit),
        )
    }

    /// merged_out — À quoi ça sert : la table sortante telle que ce contexte la voit.
    /// Exemple : guitare donne (corde, 12 403) et (micro, 1) ; luthier, à 0, est écarté.
    /// Ce qu'elle fait : `merged_out_range` sur toute la table : chaque clé de la pile, pliée ; gardée si son compte est positif, ou si sa
    /// famille est celle des structures : une structure à 0 reste une structure ; un profil à 0 disparaît.
    pub fn merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)> {
        self.merged_out_range(source_node_id, ALL_FAMROLES.0, ALL_FAMROLES.1)
    }

    /// merged_in — À quoi ça sert : la table entrante vue par le contexte, mais calculée côté source : le miroir `in` d'un calque
    /// n'est jamais lu pour un compte, la table sortante est la seule vérité.
    /// Exemple : `merged_in(corde)` rend ((1, assoc, guitare), 12 403) : le compte vient du pli de l'arête guitare →assoc→ corde.
    /// Ce qu'elle fait : `merged_in_range` sur toute la table ; même règle de conservation que `merged_out`.
    pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
        self.merged_in_range(target_node_id, ALL_FAMROLES.0, ALL_FAMROLES.1)
    }

    /// weight — À quoi ça sert : le compte d'un lien, tel que ce contexte le voit (T8.1).
    /// Exemple : `weight(guitare, assoc, corde)` rend `Some(12 403)` ; `weight(guitare, assoc, luthier)` rend `Some(0)`.
    /// Ce qu'elle fait : rend `self.fold_out(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))`.
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.fold_out(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))
    }

    /// weight_all — À quoi ça sert : le compte d'un lien, tous rôles additionnés, tel que ce contexte le voit.
    /// Exemple : `weight_all(guitare, corde)` rend `Some(12 403)` ; `weight_all(guitare, piano)` rend rien.
    /// Ce qu'elle fait : `let stats_family = self.families().stats;` (lue une fois, hors de la fermeture du filtre) ; prend
    /// `merged_out(source)`, garde les clés de cette famille dont la cible est demandée ; rien s'il n'y en a aucune, sinon la
    /// somme des comptes.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        let stats_family = self.families().stats;
        let (low, high) = family_bounds(stats_family);
        let counts: Vec<Count> = self
            .merged_out_range(source_node_id, low, high)
            .into_iter()
            .filter(|(key, _)| key.family() == stats_family && key.node == target_node_id)
            .map(|(_, count)| count)
            .collect();
        if counts.is_empty() { None } else { Some(counts.iter().sum()) }
    }

    /// find — À quoi ça sert : le hash-consing à travers la pile : un composé né dans un calque est retrouvé.
    /// Exemple : `eat{cat, mouse}` créé dans l'ouvert (id 90) : `find(&son squelette)` rend `Some(90)` ; un squelette inconnu, rien.
    /// Ce qu'elle fait : `find` dans les `adds` de chaque calque, du haut vers le bas ; le premier trouvé gagne ; sinon
    /// `self.base.find(skeleton)`.
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        self.layers
            .iter()
            .find_map(|layer| layer.adds.find(skeleton))
            .or_else(|| self.base.base_find(skeleton))
    }

    /// head_chains — À quoi ça sert : la projection (D44) a besoin des têtes de chaque partie ; dans une vue, la tête peut vivre
    /// dans la base et la partie dans un calque. On lit donc les chaînes dans toute la vue avant d'emprunter l'ouvert en mutable ;
    /// sinon E0502.
    /// Exemple : la partie (agent, `mouse{attribut: blue}`, id 70) donne (agent, 70) puis (agent, mouse).
    /// Ce qu'elle fait : pour chaque (rôle, partie), sauf les parties d'identité (`layout.projects`, D64, D74) : la partie elle-même,
    /// puis sa tête, puis la tête de sa tête, jusqu'à un nœud sans tête ; chaque nœud avec le rôle.
    pub fn head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)> {
        let layout = self.base.layout();
        let mut chains: Vec<(NodeId, NodeId)> = Vec::new();
        for &(role_node_id, part_node_id) in parts {
            if !layout.projects(role_node_id) {
                continue; // l'ancrage (D64) et l'octet d'une occurrence (D74) ne se projettent pas
            }
            let mut current_node_id = part_node_id;
            loop {
                chains.push((role_node_id, current_node_id));
                match self.head(current_node_id) {
                    Some(head_node_id) => current_node_id = head_node_id,
                    None => break,
                }
            }
        }
        chains
    }
}

/// `walk.rs`, `calque.rs`, `schema.rs` lisent un pli comme une base (le trait de l'étape 5). Tout passe par le pli. Chaque famille est
/// lue une fois par `self.families()`, avant la fermeture qui filtre.
impl<B: FoldBase + ?Sized> Read for Fold<'_, B> {
    /// layout — Ce qu'elle fait : rend `self.base.layout()` (D58 : le raisonneur y lit les familles).
    fn layout(&self) -> Layout {
        self.base.layout()
    }
    /// links_typed — Ce qu'elle fait : `merged_out_range(source)` sur la famille comptée (D96), rendu en (rôle, cible, compte).
    /// Exemple : sur l'exemple, `(assoc, corde, 12 403)` et `(assoc, micro, 1)`.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        let (low, high) = family_bounds(self.families().stats);
        self.merged_out_range(source_node_id, low, high).into_iter().map(|(key, count)| (key.role(), key.node, count)).collect()
    }
    /// closests — Ce qu'elle fait : le même algorithme que `Memory::closests` (roadmap 02 §3.3), avec `merged_out` pour les arêtes
    /// de la source et `merged_in` pour les candidats qui pointent vers la même cible avec le même rôle.
    /// Exemple : T8.5 : un voisin apporté par un calque compte.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let stats_family = self.families().stats;
        let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
        let (low, high) = family_bounds(stats_family);
        for (key_sv, w_sv) in self.merged_out_range(source_node_id, low, high) {
            if w_sv == 0 {
                continue;
            }
            let (slice_low, slice_high) = slice_bounds(key_sv.family(), key_sv.role());
            for (key_cv, w_cv) in self.merged_in_range(key_sv.node, slice_low, slice_high) {
                let candidate_node_id = key_cv.node;
                if candidate_node_id == source_node_id || w_cv == 0 {
                    continue;
                }
                *scores.entry(candidate_node_id).or_insert(0.0) += 1.0 / (1.0 / w_sv as f32 + 1.0 / w_cv as f32);
            }
        }
        let mut results: Vec<(NodeId, f32)> = scores.into_iter().collect();
        results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        results
    }
    /// motif_confidence — Ce qu'elle fait : celle de la base, `self.base.motif_confidence(…)`.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        self.base.motif_confidence(role_node_ids, head_node_id)
    }
    /// head — Ce qu'elle fait : la cible de la première clé de la tranche (`families.structure`, kind) vue par le contexte (D96 : la
    /// tranche seule, plus toute la table). Exemple : `head(90)` rend eat.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        let layout = self.base.layout();
        let (low, high) = slice_bounds(layout.families.structure, layout.kind);
        self.merged_out_range(compound_node_id, low, high).first().map(|(key, _)| key.node)
    }
    /// parts — Ce qu'elle fait : les clés de `merged_out_range` dans `families.structure`, sauf `kind`, en (rôle, partie).
    /// Exemple : `parts(90)` rend `[(agent, cat), (patient, mouse)]`.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        let layout = self.base.layout();
        let (low, high) = family_bounds(layout.families.structure);
        self.merged_out_range(compound_node_id, low, high)
            .into_iter()
            .filter(|(key, _)| key.role() != layout.kind)
            .map(|(key, _)| (key.role(), key.node))
            .collect()
    }
    /// compound_count — Ce qu'elle fait : le pli de (`families.structure`, kind, tête). Exemple : 1 après une création.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        let layout = self.base.layout();
        self.fold_out(compound_node_id, Key::new(layout.families.structure, layout.kind, self.head(compound_node_id)?))
    }
    /// numeric — Ce qu'elle fait : la valeur dans la base, sinon dans les `adds` du premier calque (du haut) qui l'a.
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.base.numeric(node_id).or_else(|| self.layers.iter().find_map(|layer| layer.adds.numeric(node_id)))
    }
    /// derived — Ce qu'elle fait : `merged_out_range` sur la tranche (`families.derived`, rôle), en (cible, compte).
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        let (low, high) = slice_bounds(self.families().derived, role_node_id);
        self.merged_out_range(source_node_id, low, high).into_iter().map(|(key, count)| (key.node, count)).collect()
    }
    /// occurrences — Ce qu'elle fait : `merged_in_range` de la partie, sur la tranche (`families.structure`, rôle), en ids.
    /// Exemple : `occurrences(cat, agent)` rend `[90]`.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        let (low, high) = slice_bounds(self.families().structure, role_node_id);
        self.merged_in_range(part_node_id, low, high).into_iter().map(|(key, _)| key.node).collect()
    }
    /// matching — Ce qu'elle fait : l'algorithme de l'étape 2 (roadmap 02 §8.2) réécrit sur `merged_in` ; les interdits par
    /// `parts`. Exemple : `matching(&[(0, kind, eat)], &[])` rend `[90]`.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        if constraints.is_empty() {
            return Vec::new();
        }
        let layout = self.base.layout();
        let mut candidate_sets: Vec<Vec<NodeId>> = constraints
            .iter()
            .map(|&(family, role_node_id, part_node_id)| {
                let (low, high) = slice_bounds(family, role_node_id);
                let sources_of = |node_id: NodeId| -> Vec<NodeId> {
                    self.merged_in_range(node_id, low, high).into_iter().map(|(key, _)| key.node).collect()
                };
                let mut candidates = sources_of(part_node_id);
                if family == layout.families.structure {
                    for group_node_id in self.occurrences(part_node_id, layout.kind) {
                        candidates.extend(sources_of(group_node_id));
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
            .filter(|compound_node_id| other_sets.iter().all(|candidates| candidates.binary_search(compound_node_id).is_ok()))
            .filter(|&compound_node_id| {
                let parts = self.parts(compound_node_id);
                !forbidden.iter().any(|forbidden_part| parts.contains(forbidden_part))
            })
            .collect()
    }
    /// links_of_family — Ce qu'elle fait : `merged_out_range(source)` sur la tranche (famille, rôle), en (cible, compte).
    fn links_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        let (low, high) = slice_bounds(family, role_node_id);
        self.merged_out_range(source_node_id, low, high).into_iter().map(|(key, count)| (key.node, count)).collect()
    }
    /// sources_of_family — Ce qu'elle fait : `merged_in_range(cible)` sur la tranche (famille, rôle), en ids de sources.
    fn sources_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        let (low, high) = slice_bounds(family, role_node_id);
        self.merged_in_range(target_node_id, low, high).into_iter().map(|(key, _)| key.node).collect()
    }
    /// edges_out — Ce qu'elle fait (D148, D155) : la table sortante de la base telle quelle quand aucun calque de la pile ne touche ce nœud
    /// (le cas de presque tous les nœuds d'un calque de travail : la version n'écrit que ses faits), sinon `merged_out` (le pli de toute la
    /// table), en (famille, rôle, cible, compte).
    fn edges_out(&self, source_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        if !self.out_touched(source_node_id) {
            return self.base.edges_out(source_node_id);
        }
        self.merged_out(source_node_id).into_iter().map(|(key, count)| (key.family(), key.role(), key.node, count)).collect()
    }
    /// edges_in — Ce qu'elle fait (D148, D155) : la table entrante de la base telle quelle quand aucun calque ne touche ce nœud, sinon
    /// `merged_in`, en (famille, rôle, source, compte).
    fn edges_in(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        if !self.in_touched(target_node_id) {
            return self.base.edges_in(target_node_id);
        }
        self.merged_in(target_node_id).into_iter().map(|(key, count)| (key.family(), key.role(), key.node, count)).collect()
    }
    /// in_degree — Ce qu'elle fait (D155) : la longueur de la table entrante de la base quand aucun calque ne touche le nœud (sans la
    /// parcourir : un type de schéma en a cent mille), sinon la table pliée comptée.
    fn in_degree(&self, target_node_id: NodeId) -> usize {
        if !self.in_touched(target_node_id) {
            return self.base.in_degree(target_node_id);
        }
        self.edges_in(target_node_id).len()
    }
    /// edges_in_visit — Ce qu'elle fait (D155) : le parcours en place de la base, arrêté à la borne, quand aucun calque ne touche le nœud
    /// (les 16 premières entrantes d'un type à cent mille occurrences sans les construire) ; sinon la table pliée parcourue.
    fn edges_in_visit(&self, target_node_id: NodeId, visit: &mut dyn FnMut(u8, NodeId, NodeId, Count) -> bool) {
        if !self.in_touched(target_node_id) {
            return self.base.edges_in_visit(target_node_id, visit);
        }
        for (family, role_node_id, source_node_id, count) in self.edges_in(target_node_id) {
            if !visit(family, role_node_id, source_node_id, count) {
                return;
            }
        }
    }
    /// in_slices — Ce qu'elle fait (D155) : les tranches de la base (par recherche dichotomique sur l'archive) quand aucun calque ne touche le
    /// nœud, sinon la table pliée regroupée par (famille, rôle).
    fn in_slices(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, usize)> {
        if !self.in_touched(target_node_id) {
            return self.base.in_slices(target_node_id);
        }
        let mut slices: Vec<(u8, NodeId, usize)> = Vec::new();
        for (family, role_node_id, _, _) in self.edges_in(target_node_id) {
            match slices.last_mut() {
                Some((last_family, last_role_node_id, size)) if *last_family == family && *last_role_node_id == role_node_id => *size += 1,
                _ => slices.push((family, role_node_id, 1)),
            }
        }
        slices
    }
    /// first_source_of_family — Ce qu'elle fait (D155) : la première source de la tranche dans la base quand aucun calque ne touche le nœud,
    /// sinon dans la table pliée.
    fn first_source_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        if !self.in_touched(target_node_id) {
            return self.base.first_source_of_family(target_node_id, family, role_node_id);
        }
        self.sources_of_family(target_node_id, family, role_node_id).first().copied()
    }
    /// exists — Ce qu'elle fait (D150) : `Fold::exists` (la base ou un calque de la pile).
    fn exists(&self, node_id: NodeId) -> bool {
        Fold::exists(self, node_id)
    }
    /// span — Ce qu'elle fait (D152) : l'étendue lue dans la base (une version n'en écrit pas).
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.base.span(node_id)
    }
}


/// La vue d'un contexte : une base gelée et partagée, des calques gelés, au plus un calque ouvert (le seul `&mut`). Ses lectures sont
/// le pli (`Fold`, étape 11) ; ses écritures vont dans l'ouvert.
pub struct View {
    pub base: Arc<Memory>,
    pub frozen: Vec<Arc<Layer>>,
    pub open: Option<Layer>,
}

impl View {
    /// families — À quoi ça sert : les numéros de famille de la base sous la vue (D58). Un calque a la disposition de la base
    /// qu'il recouvre : toutes les lectures et écritures de la vue y prennent leur famille.
    /// Exemple : une vue sur une base créée avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }` rend ces quatre
    /// numéros ; `weight` lit alors la famille 1.
    /// Ce qu'elle fait : rend `self.base.layout().families`.
    fn families(&self) -> Families {
        self.base.layout().families
    }

    /// new — À quoi ça sert : la vue d'un contexte : la base partagée, aucun calque gelé, un calque ouvert vide.
    /// Exemple : `View::new(Arc::new(t.into_memory()))` : `frozen` vide, `open` = un calque vide de la disposition de la base.
    /// Ce qu'elle fait : `let open = Some(Layer::new(base.layout()));` puis rend `View { base, frozen: Vec::new(), open }`.
    pub fn new(base: Arc<Memory>) -> View {
        let open = Some(Layer::new(base.layout()));
        View { base, frozen: Vec::new(), open }
    }

    /// fold — À quoi ça sert (étape 11) : le pli de cette vue : toutes ses lectures passent par lui.
    /// Exemple : `v.fold().weight(guitare, assoc, corde)` rend 12 403 sur l'exemple de SPEC 5.11.3.
    /// Ce qu'elle fait : rend `Fold::new(&self.base, &self.frozen, self.open.as_ref())`.
    pub fn fold(&self) -> Fold<'_> {
        Fold::new(&self.base, &self.frozen, self.open.as_ref())
    }

    /// merged_out — Exemple : guitare donne (corde, 12 403) et (micro, 1). Ce qu'elle fait : `self.fold().merged_out(…)`.
    pub fn merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)> {
        self.fold().merged_out(source_node_id)
    }

    /// merged_in — Exemple : `merged_in(corde)` rend ((1, assoc, guitare), 12 403). Ce qu'elle fait : `self.fold().merged_in(…)`.
    pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
        self.fold().merged_in(target_node_id)
    }

    /// weight — Exemple : `weight(guitare, assoc, corde)` rend `Some(12 403)`. Ce qu'elle fait : `self.fold().weight(…)`.
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.fold().weight(source_node_id, role_node_id, target_node_id)
    }

    /// weight_all — Exemple : `weight_all(guitare, corde)` rend `Some(12 403)`. Ce qu'elle fait : `self.fold().weight_all(…)`.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.fold().weight_all(source_node_id, target_node_id)
    }

    /// find — Exemple : `eat{cat, mouse}` créé dans l'ouvert (id 90) : `find(&son squelette)` rend `Some(90)`.
    /// Ce qu'elle fait : `self.fold().find(…)`.
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        self.fold().find(skeleton)
    }

    // ── écritures : dans l'ouvert seulement ──

    /// open_mut — À quoi ça sert : l'ouvert, recréé s'il a été jeté.
    /// Exemple : après `self.open = None`, `open_mut()` rend un calque neuf et le garde comme ouvert.
    /// Ce qu'elle fait : `let layout = self.base.layout();` puis rend `self.open.get_or_insert_with(|| Layer::new(layout))`.
    fn open_mut(&mut self) -> &mut Layer {
        let layout = self.base.layout();
        self.open.get_or_insert_with(|| Layer::new(layout))
    }

    /// touch_edge — À quoi ça sert : dans un calque creux, `link` refuse un nœud absent ; on fait exister les trois nœuds avant
    /// d'écrire.
    /// Exemple : `touch_edge(&mut ouvert.adds, guitare, assoc, micro)` : les trois existent dans `adds`, même si `adds` était vide.
    /// Ce qu'elle fait : `touch` de la source, du rôle et de la cible.
    fn touch_edge(delta_memory: &mut Memory, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) {
        delta_memory.touch(source_node_id);
        delta_memory.touch(role_node_id);
        delta_memory.touch(target_node_id);
    }

    /// accumulate — À quoi ça sert : écrire `+count` dans l'ouvert seulement ; la base et les gelés ne bougent jamais.
    /// Exemple : après `accumulate(guitare, assoc, micro, 1)` sur la vue, la vue lit 1 pour micro, et la base ne connaît pas micro.
    /// Ce qu'elle fait : 1. `let stats_family = self.families().stats;` (après `open_mut`, la vue est empruntée en mutable : on ne
    /// peut plus la relire) ; 2. `let open_layer = self.open_mut();` ; 3. `touch_edge` dans `open_layer.adds` ; 4. rend
    /// `open_layer.adds.link(source_node_id, stats_family, role_node_id, target_node_id, count)`.
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let stats_family = self.families().stats;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.adds, source_node_id, role_node_id, target_node_id);
        open_layer.adds.link(source_node_id, stats_family, role_node_id, target_node_id, count)
    }

    /// replace — À quoi ça sert : poser un compte exact dans l'ouvert ; il masque tout ce qui est en dessous.
    /// Exemple : après `replace(guitare, assoc, luthier, 0)`, la vue lit 0, même si v1 ajoutait 2 et la base 0.
    /// Ce qu'elle fait : comme `accumulate`, dans `open_layer.sets`, avec `set` au lieu de `link`.
    pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let stats_family = self.families().stats;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.sets, source_node_id, role_node_id, target_node_id);
        open_layer.sets.set(source_node_id, stats_family, role_node_id, target_node_id, count)
    }

    /// link_derived — À quoi ça sert : une arête dérivée dans l'ouvert (un ≈ calculé dans ce contexte).
    /// Exemple : `link_derived(chat, SIMILAIRE, renard, 820)` : `derived(chat, SIMILAIRE)` lu sur la vue contient `(renard, 820)`.
    /// Ce qu'elle fait : comme `accumulate`, dans `open_layer.adds`, avec la famille `self.families().derived` (lue avant).
    pub fn link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let derived_family = self.families().derived;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.adds, source_node_id, role_node_id, target_node_id);
        open_layer.adds.link(source_node_id, derived_family, role_node_id, target_node_id, count)
    }

    /// project — À quoi ça sert : la projection d'un composé dans l'ouvert : chaque nœud des chaînes de têtes reçoit
    /// `nœud →rôle→ tête` dans la famille comptée, sauf la tête elle-même (le pas commun au rappel et à la création).
    /// Exemple : pour `eat{agent: cat, patient: mouse}` : `cat →agent→ eat` et `mouse →patient→ eat`, +count chacun.
    /// Ce qu'elle fait : pour chaque (rôle, nœud) des chaînes : les trois nœuds existants dans `adds`, puis `link` si le nœud
    /// n'est pas la tête.
    fn project(open_layer: &mut Layer, stats_family: u8, chains: &[(NodeId, NodeId)], head_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        for &(role_node_id, chain_node_id) in chains {
            if chain_node_id == head_node_id {
                continue;
            }
            Self::touch_edge(&mut open_layer.adds, chain_node_id, role_node_id, head_node_id);
            open_layer.adds.link(chain_node_id, stats_family, role_node_id, head_node_id, count)?;
        }
        Ok(())
    }

    /// compound — À quoi ça sert : `event` et `group` dans une vue : le rappel ou la création, dans l'ouvert.
    /// Exemple : deux vues créent `eat{cat, mouse}` chacune dans son calque : deux ids ; la consolidation les réunit.
    /// Ce qu'elle fait : prend l'ouvert (recréé s'il a été jeté), puis `stack_compound` sur la base, les gelés et l'ouvert (étape 11 :
    /// le même code que les versions de la façade).
    pub fn compound(&mut self, ids: &IdSpace, skeleton: Skeleton, count: Count) -> Result<(NodeId, bool), MemoryError> {
        let layout = self.base.layout();
        let View { base, frozen, open } = self;
        let open_layer = open.get_or_insert_with(|| Layer::new(layout));
        stack_compound(&**base, frozen, open_layer, ids, skeleton, count)
    }

    /// commit — À quoi ça sert : « nouvelle version » : l'ouvert devient un gelé, un ouvert neuf commence.
    /// Exemple : après `accumulate(…)` puis `commit()`, `frozen` a un calque de plus et l'ouvert est vide ; `commit()` sur un ouvert
    /// vide ne gèle rien.
    /// Ce qu'elle fait : sort l'ouvert de la vue (`take`) ; s'il n'est pas vide, le gèle et le pousse dans `frozen` ; met un calque
    /// neuf, `Layer::new(self.base.layout())`, comme ouvert.
    pub fn commit(&mut self) {
        if let Some(open_layer) = self.open.take()
            && !open_layer.is_empty()
        {
            self.frozen.push(freeze(open_layer));
        }
        self.open = Some(Layer::new(self.base.layout()));
    }

    /// rewind — À quoi ça sert : « oublie ce que je viens de faire » : jeter l'ouvert (T8.2 : la base n'a pas bougé).
    /// Exemple : `accumulate(guitare, assoc, micro, 1)` puis `rewind()` : la vue ne connaît plus micro.
    /// Ce qu'elle fait : remplace l'ouvert par `Some(Layer::new(self.base.layout()))`.
    pub fn rewind(&mut self) {
        self.open = Some(Layer::new(self.base.layout()));
    }
}

/// `walk.rs` lit une vue comme une base (le trait de l'étape 5) : chaque lecture est celle du pli (`Fold`, étape 11).
impl Read for View {
    fn layout(&self) -> Layout {
        self.base.layout()
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        self.fold().links_typed(source_node_id)
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        self.fold().closests(source_node_id)
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        self.base.motif_confidence(role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.fold().head(compound_node_id)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        self.fold().parts(compound_node_id)
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        self.fold().compound_count(compound_node_id)
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.fold().numeric(node_id)
    }
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.fold().derived(source_node_id, role_node_id)
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        self.fold().occurrences(part_node_id, role_node_id)
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        self.fold().matching(constraints, forbidden)
    }
    fn links_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.fold().links_of_family(source_node_id, family, role_node_id)
    }
    fn sources_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        self.fold().sources_of_family(target_node_id, family, role_node_id)
    }
    fn edges_out(&self, source_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.fold().edges_out(source_node_id)
    }
    fn edges_in(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.fold().edges_in(target_node_id)
    }
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        Memory::span(&self.base, node_id)
    }
}

/// stack_compound — À quoi ça sert (étape 11) : `compound` sur une pile quelconque (une `View`, une version de la façade) : le rappel
/// ou la création d'un composé, écrit dans l'ouvert, la projection comprise.
/// Exemple : deux vues créent `eat{cat, mouse}` chacune dans son calque : deux ids ; la consolidation les réunit ; dans une version
/// posée sur un calque, `retour{valeur: 0, dans: est_date}` créé dans l'ouvert est invisible depuis la base.
/// Ce qu'elle fait, en lisant d'abord (le pli de la pile, AVANT d'emprunter l'ouvert en mutable ; sinon E0502) : la tête du
/// squelette (refus `NENode` sans tête) ; `find` dans la pile ; les chaînes de têtes des parties (`head_chains`). Si le composé est
/// trouvé : y fait exister le composé, `kind` et la tête dans l'ouvert ; `+count` sur l'arête (`families.structure`, kind, tête) ;
/// la projection. Rend (id, faux). Sinon : un id de l'`IdSpace` ; le composé, chaque partie et chaque rôle existants dans l'ouvert ;
/// `insert_compound_raw` (la structure seule) ; la même projection. Rend (id, vrai). Une règle de schéma (tête `layout.rule`, D79) n'a pas
/// de chaînes : rien n'est projeté.
pub(crate) fn stack_compound<B: FoldBase + ?Sized>(base: &B, frozen: &[Arc<Layer>], open_layer: &mut Layer, ids: &IdSpace, skeleton: Skeleton, count: Count) -> Result<(NodeId, bool), MemoryError> {
    let layout = base.layout();
    let (structure_family, stats_family, kind_node_id) = (layout.families.structure, layout.families.stats, layout.kind);
    let head_node_id = skeleton.head(&layout).ok_or(MemoryError::NENode)?;
    let (found_node_id, chains) = {
        let fold = Fold::new(base, frozen, Some(&*open_layer));
        let found_node_id = fold.find(&skeleton);
        let parts = match found_node_id {
            Some(compound_node_id) => fold.parts(compound_node_id),
            None => skeleton.parts(&layout),
        };
        // une règle de schéma (D79) ne se projette pas : aucune chaîne
        let chains = if layout.projects_head(head_node_id) { fold.head_chains(&parts) } else { Vec::new() };
        (found_node_id, chains)
    };
    if let Some(compound_node_id) = found_node_id {
        View::touch_edge(&mut open_layer.adds, compound_node_id, kind_node_id, head_node_id);
        open_layer.adds.link(compound_node_id, structure_family, kind_node_id, head_node_id, count)?;
        View::project(open_layer, stats_family, &chains, head_node_id, count)?;
        return Ok((compound_node_id, false));
    }
    let compound_node_id = ids.next();
    open_layer.adds.touch(compound_node_id);
    for key in &skeleton.0 {
        open_layer.adds.touch(key.node);
        open_layer.adds.touch(key.role());
    }
    open_layer.adds.insert_compound_raw(compound_node_id, &skeleton, count)?;
    View::project(open_layer, stats_family, &chains, head_node_id, count)?;
    Ok((compound_node_id, true))
}

// ═══════════════════════════════════════ la consolidation ═══════════════════════════════════════

/// replay_into — À quoi ça sert : recopier toutes les arêtes d'une mémoire dans une autre, en remplacement ou en ajout.
/// Exemple : `replay_into(&v1.adds, &mut résultat.adds, false)` ajoute corde +3 et luthier +2 aux ajouts du résultat.
/// Ce qu'elle fait : pour chaque nœud source et chaque arête de sa table sortante : fait exister les trois nœuds dans la cible,
/// puis `set_raw` ou `link_raw`.
fn replay_into(source_memory: &Memory, target_memory: &mut Memory, as_set: bool) -> Result<(), MemoryError> {
    for source_node_id in source_memory.ids() {
        for (key, edge) in source_memory.out(source_node_id).unwrap().iter() {
            target_memory.touch(source_node_id);
            target_memory.touch(key.node);
            target_memory.touch(key.role());
            if as_set {
                target_memory.set_raw(source_node_id, *key, edge.count)?;
            } else {
                target_memory.link_raw(source_node_id, *key, edge.count)?;
            }
        }
    }
    Ok(())
}

/// consolidate — À quoi ça sert : plusieurs calques deviennent un seul calque équivalent (T8.8 : consolider donne la même lecture que
/// la vue).
/// Exemple : v1 puis v2 donnent un calque avec corde +3 en ajout et luthier = 0 en remplacement ; le luthier +2 a disparu.
/// Ce qu'elle fait : un calque neuf, `Layer::new(layout)` ; pour chaque calque, du plus ancien au plus récent : rejoue ses `sets`
/// dans les `sets` du résultat ; pour chaque arête de ses `sets`, retire du `adds` du résultat cette arête et son miroir (un
/// remplacement efface les ajouts DU DESSOUS) ; puis rejoue ses `adds` dans les `adds` du résultat (les ajouts du même calque
/// s'ajoutent au remplacement, comme dans le pli — D78).
pub fn consolidate(layout: Layout, layers: &[Arc<Layer>]) -> Result<Layer, MemoryError> {
    let mut merged_layer = Layer::new(layout);
    for layer in layers {
        replay_into(&layer.sets, &mut merged_layer.sets, true)?;
        for source_node_id in layer.sets.ids() {
            for (key, _) in layer.sets.out(source_node_id).unwrap().iter() {
                if let Some(adjacency) = merged_layer.adds.out_mut(source_node_id) {
                    adjacency.remove(*key);
                }
                if let Some(adjacency) = merged_layer.adds.in_mut(key.node) {
                    adjacency.remove(key.with_node(source_node_id));
                }
            }
        }
        replay_into(&layer.adds, &mut merged_layer.adds, false)?;
    }
    Ok(merged_layer)
}

/// consolidate_into_base — À quoi ça sert : la nuit côté données : les calques du jour versés dans une base neuve, avec le
/// hash-consing. Rend aussi la table des ids fusionnés.
/// Exemple (T8.14) : deux calques créent chacun `eat{cat, mouse}`, ids 90 et 91 : la base neuve n'a que 90, compte 2, les
/// occurrences réunies, `cat →agent→ eat` à 2 ; la table rendue contient `91 → 90`.
/// Ce qu'elle fait : une copie de la base par `clone_all` ; une table `alias` d'id fusionné vers id survivant ; une fonction
/// `translate` qui rend l'alias d'un id, ou l'id. Puis, par calque, dans l'ordre :
///   1. Ses composés, par id croissant (les parties avant les contenants). Pour chacun, son compte dans le calque. S'il est déjà un
///      composé dans la base copiée, c'est un rappel : le calque ne porte qu'un delta sur `kind` ; `bump_raw`. Sinon, son squelette
///      traduit (chaque partie passée par `translate`, puis retrié) ; si `find` le trouve dans la base copiée : l'inscrire dans
///      `alias` vers l'existant (s'ils diffèrent) et `bump_raw` sur l'existant ; sinon faire exister le composé, ses parties et ses
///      rôles, et `insert_compound_raw`.
///   2. Ses arêtes de remplacement : source et cible traduites, les trois nœuds existants, `set_raw`.
///   3. Ses autres arêtes d'ajout (tout sauf la famille des structures, lue une fois avant la boucle) : source et cible traduites,
///      sautée si elles deviennent égales, les trois nœuds existants, `link_raw`. Les remplacements passent AVANT les ajouts du même
///      calque (D78) : le pli (`fold_out`) lit « le remplacement plus les ajouts du même calque » ; la base consolidée lit la même
///      valeur.
pub fn consolidate_into_base(base: &Memory, layers: &[Arc<Layer>]) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    let mut merged_memory = base.clone_all();
    let alias = consolidate_in_place(&mut merged_memory, layers)?;
    Ok((merged_memory, alias))
}

/// consolidate_in_place — À quoi ça sert (D94) : la même consolidation, versée DANS la base au lieu d'une copie : la nuit possède sa
/// base (`&mut`), recopier les 910 955 nœuds de la canonique avant chaque calque dérivé ne sert à rien.
/// Exemple : `consolidate_in_place(&mut base, &[similaires])` laisse `base` égale, arête pour arête, à la base que rendrait
/// `consolidate_into_base(&base, &[similaires])` (`clone_all` est une copie fidèle : arêtes, marges, comptes, `z_alpha`, colonnes).
/// Ce qu'elle fait : les trois étapes de `consolidate_into_base` (composés, remplacements, ajouts), écrites dans `base` ; rend la table
/// des ids fusionnés. Une erreur laisse la base à moitié écrite : la nuit, seule appelante, la tient pour impossible (`expect`).
pub fn consolidate_in_place(merged_memory: &mut Memory, layers: &[Arc<Layer>]) -> Result<FxHashMap<NodeId, NodeId>, MemoryError> {
    Ok(consolidate_in_place_with(merged_memory, layers, FxHashMap::default(), &|_| None)?.0)
}

/// consolidate_in_place_with — À quoi ça sert (D112) : la consolidation, quand les calques portent des ids qui ne sont pas ceux de la
/// base : une version à ids propres numérote ses nœuds à partir de 2³¹ ; la base est un tableau dense, ces ids n'y entrent pas. Ils
/// sont renumérotés pendant la consolidation : `seed` traduit d'avance les nœuds qui ne sont pas des composés (un calque créé dans la
/// version, le nombre de l'octet d'une occurrence neuve) ; `fresh` donne un id de la base à un composé neuf qui en a besoin (rien : il
/// garde le sien, le cas de la nuit et d'une version ordinaire).
/// Exemple : `seed = {2³¹+3 → 501}`, `fresh(2³¹+7) = Some(502)` : le calque créé dans la version devient 501, l'occurrence neuve 502 ; la
/// table rendue contient ces deux traductions ; le nombre rendu à côté ne compte que les composés réunis à un composé existant.
/// Ce qu'elle fait : les trois étapes de `consolidate_into_base`, chaque nœud, rôle compris, passé par la table ; un composé déjà
/// dans la base est cherché par son id TRADUIT (un composé né et réuni dans un calque plus ancien n'est pas recréé par un calque plus
/// récent qui ne porte que son compte) ; un composé neuf reçoit `fresh(id)` s'il en rend un. Rend (la table, le nombre de réunions).
pub fn consolidate_in_place_with(
    merged_memory: &mut Memory,
    layers: &[Arc<Layer>],
    seed: FxHashMap<NodeId, NodeId>,
    fresh: &dyn Fn(NodeId) -> Option<NodeId>,
) -> Result<(FxHashMap<NodeId, NodeId>, usize), MemoryError> {
    let structure_family = merged_memory.layout().families.structure;
    let mut alias: FxHashMap<NodeId, NodeId> = seed;
    let mut merged_count = 0;
    // une table vide (la nuit, une version ordinaire sans réunion) : aucune recherche
    let translate = |alias: &FxHashMap<NodeId, NodeId>, node_id: NodeId| -> NodeId {
        if alias.is_empty() { node_id } else { *alias.get(&node_id).unwrap_or(&node_id) }
    };
    // le rôle n'est traduit que pour une renumérotation (D112 : un rôle peut être né dans une version à ids propres) ; ailleurs, la
    // table ne contient que des composés, jamais un rôle
    let renumbering = !alias.is_empty();
    let translate_key = |alias: &FxHashMap<NodeId, NodeId>, key: &Key| -> Key {
        if renumbering { Key::new(key.family(), translate(alias, key.role()), translate(alias, key.node)) } else { key.with_node(translate(alias, key.node)) }
    };
    for layer in layers {
        // 1. les composés du calque, par id croissant (les parties avant les contenants)
        let mut compound_node_ids: Vec<NodeId> = layer.adds.ids().into_iter().filter(|&node_id| layer.adds.is_compound(node_id)).collect();
        compound_node_ids.sort_unstable();
        for compound_node_id in compound_node_ids {
            let count = layer.adds.compound_count(compound_node_id).unwrap_or(0);
            let known_node_id = translate(&alias, compound_node_id);
            if merged_memory.is_compound(known_node_id) {
                // un rappel : le calque ne porte qu'un delta sur `kind`
                merged_memory.bump_raw(known_node_id, count)?;
                continue;
            }
            let skeleton = layer.adds.skeleton_of(compound_node_id).expect("un composé du calque a son squelette");
            let mut translated_skeleton = Skeleton(skeleton.0.iter().map(|key| translate_key(&alias, key)).collect());
            translated_skeleton.0.sort_unstable();
            match merged_memory.find(&translated_skeleton) {
                Some(existing_node_id) => {
                    if existing_node_id != compound_node_id {
                        alias.insert(compound_node_id, existing_node_id);
                        merged_count += 1;
                    }
                    merged_memory.bump_raw(existing_node_id, count)?;
                }
                None => {
                    let target_node_id = match fresh(compound_node_id) {
                        Some(new_node_id) => {
                            alias.insert(compound_node_id, new_node_id);
                            new_node_id
                        }
                        None => compound_node_id,
                    };
                    merged_memory.touch(target_node_id);
                    for key in &translated_skeleton.0 {
                        merged_memory.touch(key.node);
                        merged_memory.touch(key.role());
                    }
                    merged_memory.insert_compound_raw(target_node_id, &translated_skeleton, count)?;
                }
            }
        }
        // 2. les remplacements, AVANT les ajouts du même calque : le pli lit « remplacement + ajouts du même calque » (fold_out) ; la
        //    consolidation doit rendre la même valeur (D78 : une version qui retire puis rajoute sur une même arête)
        for node_id in layer.sets.ids() {
            for (key, edge) in layer.sets.out(node_id).unwrap().iter() {
                let (source_node_id, translated_key) = (translate(&alias, node_id), translate_key(&alias, key));
                merged_memory.touch(source_node_id);
                merged_memory.touch(translated_key.node);
                merged_memory.touch(translated_key.role());
                merged_memory.set_raw(source_node_id, translated_key, edge.count)?;
            }
        }
        // 3. les autres arêtes d'ajout (comptées, natures, dérivées, libres), ids traduits
        for node_id in layer.adds.ids() {
            for (key, edge) in layer.adds.out(node_id).unwrap().iter() {
                if key.family() == structure_family {
                    continue;
                }
                let (source_node_id, translated_key) = (translate(&alias, node_id), translate_key(&alias, key));
                if source_node_id == translated_key.node {
                    continue;
                }
                merged_memory.touch(source_node_id);
                merged_memory.touch(translated_key.node);
                merged_memory.touch(translated_key.role());
                merged_memory.link_raw(source_node_id, translated_key, edge.count)?;
            }
        }
    }
    Ok((alias, merged_count))
}

/// set_conflicts — À quoi ça sert : signaler les arêtes que deux contextes ont remplacées chacun de leur côté (D40.8 : le dernier
/// gagne, mais on le dit).
/// Exemple : `v_a.sets { guitare → corde = 5 }` et `v_b.sets { guitare → corde = 9 }` → `[(guitare, Key{1‖assoc, corde})]`.
/// Ce qu'elle fait : une table de (source, clé) vers un nombre d'écrivains, incrémenté pour chaque arête de chaque `sets` ; rend
/// les entrées à plus d'un, triées.
pub fn set_conflicts(layers: &[Arc<Layer>]) -> Vec<(NodeId, Key)> {
    let mut writers: FxHashMap<(NodeId, Key), usize> = FxHashMap::default();
    for layer in layers {
        for source_node_id in layer.sets.ids() {
            for (key, _) in layer.sets.out(source_node_id).unwrap().iter() {
                *writers.entry((source_node_id, *key)).or_insert(0) += 1;
            }
        }
    }
    let mut conflicts: Vec<(NodeId, Key)> =
        writers.into_iter().filter(|(_, writer_count)| *writer_count > 1).map(|(edge_address, _)| edge_address).collect();
    conflicts.sort();
    conflicts
}

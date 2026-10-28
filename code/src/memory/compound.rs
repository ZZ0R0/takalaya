use super::*;
use std::hash::{Hash, Hasher};

/// Les clés d'un composé (sa tête et ses parties), triées : la forme qui ne dépend pas de l'ordre des parties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);

impl Skeleton {
    // dans impl Skeleton
    /// À quoi ça sert : construire le squelette d'une structure donnée par sa tête et ses parties, dans n'importe quel
    /// ordre. C'est lui que `find` cherche et que `insert_compound` (pas 6) range.
    ///
    /// Exemple : `canonical(&layout, 56, &[(60, 58), (59, 57)])` et `canonical(&layout, 56, &[(59, 57), (60, 58)])`
    /// rendent le même squelette, celui du §5.2.
    ///
    /// Ce qu'elle fait :
    ///   1. transforme chaque paire (rôle, partie) en `Key::new(layout.families.structure, rôle, partie)` et les met dans un `Vec` ;
    ///   2. y ajoute la clé de la tête, `Key::new(layout.families.structure, layout.kind, head_node_id)` ;
    ///   3. trie le `Vec` (`sort_unstable` : l'ordre des clés égales n'a pas d'importance) ; ne retire pas les doublons ;
    ///   4. rend `Skeleton(keys)`.
    pub fn canonical(
        layout: &Layout,
        head_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Skeleton {
        let mut skeleton = Vec::new();
        skeleton.push(Key::new(
            layout.families.structure,
            layout.kind,
            head_node_id,
        ));
        for (role_node_id, destination_node_id) in parts {
            skeleton.push(Key::new(
                layout.families.structure,
                *role_node_id,
                *destination_node_id,
            ));
        }
        skeleton.sort_unstable();
        Skeleton(skeleton)
    }

    // dans impl Skeleton
    /// À quoi ça sert : l'empreinte du squelette, la clé de la table `skeletons`. Deux squelettes égaux ont toujours la
    /// même empreinte ; deux squelettes différents en ont presque toujours une différente.
    ///
    /// Exemple : les deux squelettes du §5.2 ont la même empreinte ; celui de « army construit dam » avec les rôles
    /// échangés, `canonical(&layout, 56, &[(59, 58), (60, 57)])`, en a une autre.
    ///
    /// Ce qu'elle fait : crée un `rustc_hash::FxHasher::default()` ; pour chaque clé, dans l'ordre du `Vec`, appelle
    /// `key.family.hash(&mut hasher)`, `key.role.hash(&mut hasher)` puis `key.node.hash(&mut hasher)` (les trois champs de la clé
    /// élargie, D61) ; rend `hasher.finish()`.
    /// (`hash` vient du trait `Hash`, `finish` du trait `Hasher` : d'où le `use std::hash::{Hash, Hasher};`.)
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = rustc_hash::FxHasher::default();
        for key in self.0.iter() {
            key.family.hash(&mut hasher);
            key.role.hash(&mut hasher);
            key.node.hash(&mut hasher);
        }
        hasher.finish()
    }

    // dans impl Skeleton
    /// À quoi ça sert : la tête d'un squelette.
    ///
    /// Exemple : le squelette du §5.2 donne `Some(56)`.
    ///
    /// Ce qu'elle fait : calcule `Key::famrole(layout.families.structure, layout.kind)` ; cherche (`find`) la première clé qui a
    /// cette paire (famille, rôle) ; rend son `node`.
    pub fn head(&self, layout: &Layout) -> Option<NodeId> {
        let famrole = Key::famrole(layout.families.structure, layout.kind);
        self.0
            .iter()
            .find(|key| key.family_role() == famrole)
            .map(|key| key.node)
    }

    // dans impl Skeleton
    /// À quoi ça sert : les parties d'un squelette, sans la tête, en (rôle, partie).
    ///
    /// Exemple : le squelette du §5.2 donne `[(59, 57), (60, 58)]`.
    ///
    /// Ce qu'elle fait : garde les clés dont la paire (famille, rôle) n'est pas celle de la tête ; rend `(key.role(), key.node)`
    /// pour chacune.
    pub fn parts(&self, layout: &Layout) -> Vec<(NodeId, NodeId)> {
        let famrole = Key::famrole(layout.families.structure, layout.kind);
        self.0
            .iter()
            .filter(|key| key.family_role() != famrole)
            .map(|key| (key.role(), key.node))
            .collect()
    }
}

impl Memory {
    // dans impl Memory
    /// À quoi ça sert : le `famrole` de l'arête de tête, calculé une fois, pour ne pas le réécrire dans chaque fonction.
    ///
    /// Exemple : dans la base de l'exemple (`families.structure` 0, `kind` 1), rend la paire `(0, 1)`.
    ///
    /// Ce qu'elle fait : rend `Key::famrole(self.layout.families.structure, self.layout.kind)`.
    fn kind_famrole(&self) -> (u8, NodeId) {
        Key::famrole(self.layout.families.structure, self.layout.kind)
    }

    // dans impl Memory
    /// À quoi ça sert : la tête d'un composé. Sert aussi de test « est-ce un composé ? ».
    ///
    /// Exemple : `head(61)` rend `Some(56)` ; `head(57)` rend `None` (army n'est pas un composé) ; un id inexistant, `None`.
    ///
    /// Ce qu'elle fait : prend la table sortante (`self.out(id)?`) ; prend sa tranche `slice(self.kind_famrole())` ; rend
    /// le `node` de la première arête de la tranche (`next()`), s'il y en a une.
    pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.out(compound_node_id)?
            .slice(self.kind_famrole())
            .next()
            .map(|(key, _)| key.node)
    }

    // dans impl Memory
    /// À quoi ça sert : « ce nœud est-il un composé ? ».
    ///
    /// Exemple : 61 vrai ; 57 faux.
    ///
    /// Ce qu'elle fait : rend `self.head(node_id).is_some()`.
    pub fn is_compound(&self, node_id: NodeId) -> bool {
        self.head(node_id).is_some()
    }

    // dans impl Memory
    /// À quoi ça sert : le nombre de fois où ce composé a été lu. Il est rangé dans le compte de l'arête de tête.
    ///
    /// Exemple : `compound_count(61)` rend `Some(1)` ; après une deuxième lecture de la phrase, `Some(2)` ; `compound_count(57)`, `None`.
    ///
    /// Ce qu'elle fait : la même tranche que `head`, mais rend le `count` de la première arête au lieu de son `node`.
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        self.out(compound_node_id)?
            .slice(self.kind_famrole())
            .next()
            .map(|(_, edge)| edge.count)
    }

    // dans impl Memory
    /// À quoi ça sert : les parties d'un composé, sans la tête : ce que `render` affiche, ce que la projection (pas 6) parcourt.
    ///
    /// Exemple : `parts(61)` rend `[(59, 57), (60, 58)]` ; `parts(57)` rend `[]`.
    ///
    /// Ce qu'elle fait : si la table sortante existe, parcourt sa famille `self.layout.families.structure` (`family(…)`), écarte
    /// l'arête dont `key.role()` vaut `self.layout.kind`, rend `(key.role(), key.node)` pour les autres ; sinon une liste vide.
    pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        match self.out(compound_node_id) {
            Some(adjacency) => adjacency
                .family(self.layout.families.structure)
                .filter(|(key, _)| key.role() != self.layout.kind)
                .map(|(key, _)| (key.role(), key.node))
                .collect(),
            None => Vec::new(),
        }
    }

    // dans impl Memory
    /// À quoi ça sert : relire le squelette d'un composé existant (la nuit et l'export, étapes 8 et 9, s'en servent pour
    /// le reconstruire ailleurs).
    ///
    /// Exemple : `skeleton_of(61)` rend le squelette du §5.2 ; `skeleton_of(57)` rend `None`.
    ///
    /// Ce qu'elle fait : copie (`*key`) toutes les clés de la famille `self.layout.families.structure` de la table sortante dans un
    /// `Vec<Key>` ; s'il est vide, rend `None` ; sinon `Some(Skeleton(keys))`. Les clés sont déjà triées : la table l'est.
    pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
        let keys: Vec<Key> = self
            .out(compound_node_id)?
            .family(self.layout.families.structure)
            .map(|(key, _)| *key)
            .collect();
        if keys.is_empty() {
            None
        } else {
            Some(Skeleton(keys))
        }
    }

    // dans impl Memory
    /// À quoi ça sert : les composés dans lesquels ce nœud tient ce rôle. C'est la lecture de base de `matching` (pas 8).
    ///
    /// Exemple : `occurrences(57, 59)` (army, agent) rend `[61]` ; `occurrences(56, 1)` (build, kind) rend tous les
    /// composés dont build est la tête.
    ///
    /// Ce qu'elle fait : rend `self.sources(part_node_id, self.layout.families.structure, role_node_id)` (la lecture de la table
    /// entrante écrite au pas 3.2).
    pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        self.sources(part_node_id, self.layout.families.structure, role_node_id)
    }

    // dans impl Memory
    /// À quoi ça sert : « ce composé est-il un fait de premier plan ? » — c'est-à-dire : n'est-il la partie d'aucun autre
    /// composé ? Dans « les scientifiques croient que la Terre se réchauffe », « la Terre se réchauffe » est une partie : ce
    /// n'est pas un fait affirmé (étape 3).
    ///
    /// Exemple : `is_top_level(61)` rend vrai : aucun composé ne contient 61. `is_top_level(57)` rend faux : army n'est pas
    /// un composé.
    ///
    /// Ce qu'elle fait : vrai si `self.is_compound(id)` ET si la famille `self.layout.families.structure` de sa table entrante est
    /// vide (`family(…).next().is_none()`) ; une table entrante absente compte comme vide.
    pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
        self.is_compound(compound_node_id)
            && self
                .r#in(compound_node_id)
                .map(|adjacency| {
                    adjacency
                        .family(self.layout.families.structure)
                        .next()
                        .is_none()
                })
                .unwrap_or(true)
    }

    // dans impl Memory
    /// À quoi ça sert : vérifier que le composé trouvé par l'empreinte a bien ce squelette (§5.2).
    ///
    /// Exemple : (61, le squelette du §5.2) rend vrai ; (61, le squelette des rôles échangés) rend faux.
    ///
    /// Ce qu'elle fait : prend la table sortante (faux si elle n'existe pas) ; compare les clés de sa famille
    /// `self.layout.families.structure` aux clés du squelette, une à une, dans l'ordre : les deux listes sont triées, donc
    /// `iterateur_des_clés.eq(skeleton.0.iter().copied())` suffit.
    fn skeleton_matches(&self, compound_node_id: NodeId, skeleton: &Skeleton) -> bool {
        match self.out(compound_node_id) {
            Some(adjacency) => adjacency
                .family(self.layout.families.structure)
                .map(|(key, _)| *key)
                .eq(skeleton.0.iter().copied()),
            None => false,
        }
    }

    // dans impl Memory
    /// À quoi ça sert : « ce composé existe-t-il déjà ? » — le hash-consing, sans rien créer.
    ///
    /// Exemple : `find(&canonical(&layout, 56, &[(60, 58), (59, 57)]))` rend `Some(61)` ;
    /// `find(&canonical(&layout, 56, &[(59, 57)]))` rend `None` (pas la même structure : une partie de moins).
    ///
    /// Ce qu'elle fait :
    ///   1. calcule `skeleton.fingerprint()` ;
    ///   2. si `self.skeletons` contient cette empreinte et que `skeleton_matches` confirme l'id trouvé, rend cet id ;
    ///   3. sinon, prend la liste `self.collisions` de cette empreinte (rien si elle n'existe pas) et rend le premier id
    ///      qui passe `skeleton_matches` ;
    ///   4. sinon `None`.
    ///
    /// Idiome : l'étape 2 s'écrit `if let Some(&id) = self.skeletons.get(&fp) && self.skeleton_matches(id, skeleton) { return Some(id); }`.
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        let fingerprint = skeleton.fingerprint();
        if let Some(&node_id) = self.skeletons.get(&fingerprint)
            && self.skeleton_matches(node_id, skeleton)
        {
            return Some(node_id);
        }
        self.collisions
            .get(&fingerprint)?
            .iter()
            .find(|&&collided| self.skeleton_matches(collided, skeleton))
            .copied()
    }

    // dans impl Memory
    /// À quoi ça sert : poser un composé neuf, dont l'id existe déjà (créé par la façade : `ids.next()` puis `touch`).
    ///
    /// Exemple : sur la base du pas 4, après `touch(61)`, `insert_compound(61, canonical(&layout, 56, &[(59, 57), (60, 58)]), 1)`
    /// écrit les trois arêtes du §5.1, range l'empreinte, et projette : ensuite `compound_count(61)` vaut `Some(1)`,
    /// `weight(57, 1, 59, 56)` (1 : la famille comptée de la base) vaut `Some(1)`, `find(…le même squelette…)` rend `Some(61)`.
    /// Refus : un nœud du squelette (partie ou rôle) qui n'existe pas → `NENode` ; un id qui a déjà des arêtes sortantes
    /// → `AlreadyCompound`. Dans les deux cas, rien n'est écrit.
    ///
    /// Ce qu'elle fait :
    ///   1. Vérifier, AVANT toute écriture : `compound_node_id` existe (sinon `NENode`) ; pour chaque clé du squelette,
    ///      `key.node` et `key.role()` existent (sinon `NENode`) ; la table sortante de `compound_node_id` est vide
    ///      (sinon `AlreadyCompound`). Vérifier d'abord évite de laisser un composé à moitié écrit.
    ///   2. Prendre la tête : `skeleton.head(&self.layout)` (sinon `NENode`).
    ///   3. Écrire l'arête de tête avec le compte : `self.link(id, self.layout.families.structure, self.layout.kind, tête, count)?`.
    ///   4. Écrire chaque partie avec le compte 1 : pour chaque clé dont `key.role() != self.layout.kind`,
    ///      `self.link(id, self.layout.families.structure, key.role(), key.node, 1)?`. Les miroirs écrits par `link` sont les
    ///      occurrences du pas 5.
    ///   5. Ranger l'empreinte : `let fingerprint = skeleton.fingerprint();` ; si `self.skeletons` ne la contient pas,
    ///      `self.skeletons.insert(fingerprint, id)` ; sinon `self.collisions.entry(fingerprint).or_default().push(id)`.
    ///   6. Projeter : `self.project(id, count)`.
    ///
    /// Aucune nature n'est écrite : celle d'un composé se déduit de sa tête (pas 4, §4.1).
    pub fn insert_compound(
        &mut self,
        compound_node_id: NodeId,
        skeleton: Skeleton,
        count: Count,
    ) -> Result<(), MemoryError> {
        if !self.exists(compound_node_id) {
            return Err(MemoryError::NENode);
        }
        for key in skeleton.0.iter() {
            if !(self.exists(key.node) && self.exists(key.role())) {
                return Err(MemoryError::NENode);
            }
        }
        if self.is_compound(compound_node_id) || !self.out(compound_node_id).unwrap().is_empty() {
            return Err(MemoryError::AlreadyCompound);
        }
        let head_node_id = skeleton.head(&self.layout).ok_or(MemoryError::NENode)?;
        // D118 : la sorte d'une règle, lue dans le squelette (ses parties ne sont pas encore écrites quand la tête l'est)
        let rule_sort = (head_node_id == self.layout.rule)
            .then(|| skeleton.0.iter().find(|key| key.role() == crate::reserved::SORTE).map(|key| key.node))
            .flatten();
        self.link_with(compound_node_id, self.layout.families.structure, self.layout.kind, head_node_id, count, rule_sort)?;
        for key in skeleton.0.iter() {
            if key.role() != self.layout.kind {
                self.link(
                    compound_node_id,
                    self.layout.families.structure,
                    key.role(),
                    key.node,
                    1,
                )?;
            }
        }
        let fingerprint = skeleton.fingerprint();
        if let std::collections::hash_map::Entry::Vacant(e) = self.skeletons.entry(fingerprint) {
            e.insert(compound_node_id);
        } else {
            self.collisions
                .entry(fingerprint)
                .or_default()
                .push(compound_node_id)
        }
        self.project(compound_node_id, count)
    }

    // dans impl Memory
    /// À quoi ça sert : compter une lecture de plus d'un composé déjà posé (c'est ce que fait le hash-consing quand `find`
    /// le retrouve), et projeter cette lecture.
    ///
    /// Exemple : `bump(61, 2)` : `compound_count(61)` passe de 1 à 3, et `weight(57, 1, 59, 56)` (army →agent→ build)
    /// passe de 1 à 3. `bump(57, 1)` est refusé par `NENode` : army n'est pas un composé.
    ///
    /// Ce qu'elle fait :
    ///   1. prend la tête : `self.head(id).ok_or(MemoryError::NENode)?` ;
    ///   2. `self.link(id, self.layout.families.structure, self.layout.kind, tête, count)?` : le compte de l'arête de tête monte ;
    ///   3. `self.project(id, count)`.
    pub fn bump(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let head = self.head(compound_node_id).ok_or(MemoryError::NENode)?;
        self.link(
            compound_node_id,
            self.layout.families.structure,
            self.layout.kind,
            head,
            count,
        )?;
        self.project(compound_node_id, count)
    }

    /// set_count — À quoi ça sert : fixer le compte d'un composé (une correction humaine, comme `set` pour un lien) : à 0, le
    /// composé reste connu (son squelette, ses parties) mais ne pèse plus rien ; c'est ce que le test d'éditabilité (Cortex, PLAN
    /// §4.3) demande pour remplacer un événement par un autre.
    ///
    /// Exemple : après `bump(61, 2)` (compte 3), `set_count(61, 0)` : `compound_count(61)` rend `Some(0)` ; `set_count(57, 1)` est
    /// refusé par `NENode` : army n'est pas un composé. Les projections déjà écrites dans le profil (army →agent→ build) ne
    /// bougent pas : elles sont des comptes de lecture, pas une vue du composé.
    ///
    /// Ce qu'elle fait : prend la tête (`head`, refus `NENode`) ; `set` de l'arête (`self.layout.families.structure`,
    /// `self.layout.kind`, tête) à `count`.
    pub fn set_count(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let head_node_id = self.head(compound_node_id).ok_or(MemoryError::NENode)?;
        self.set(compound_node_id, self.layout.families.structure, self.layout.kind, head_node_id, count)
    }

    // dans impl Memory
    /// À quoi ça sert : écrire dans le profil ce que le composé apprend sur ses parties et sur leurs têtes (§6.2).
    ///
    /// Exemple : pour 61, écrit army →agent→ build et dam →patient→ build, chacun avec `count`. Pour un composé dont
    /// l'agent est le groupe 63 = army{attribut: united_states}, écrit 63 →agent→ build ET army →agent→ build.
    ///
    /// Ce qu'elle fait :
    ///   1. prend la tête du composé (sinon `NENode`) ;
    ///   2. pour chaque (rôle, partie) de `self.parts(id)`, sauf les parties d'identité (`!self.layout.projects(rôle)` : l'ancrage
    ///      `dans`, D64, et l'occurrence `octet`, D74 — elles font l'identité du composé, pas le profil) :
    ///      a. `let mut current = partie;`
    ///      b. en boucle : si `current != tête`, écrit `self.link(current, self.layout.families.stats, rôle, tête, count)?` ;
    ///      puis, si `current` a une tête (`self.head(current)`), `current` devient cette tête et on recommence ;
    ///      sinon on sort de la boucle ;
    ///   3. rend `Ok(())`.
    ///
    /// Le test `current != tête` évite un lien réflexif quand une partie a la même tête que le composé (un groupe
    /// `build{…}` dans un événement de tête build) : `link` le refuserait.
    /// Idiome : `self.parts(id)` rend un `Vec` (une copie), donc la boucle peut appeler `self.link` (qui emprunte
    /// `self` en mutable) sans conflit d'emprunt.
    fn project(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let head = self.head(compound_node_id).ok_or(MemoryError::NENode)?;
        if !self.layout.projects_head(head) {
            return Ok(()); // une règle de schéma (D79) est une donnée, pas un fait lu
        }
        let parts = self.parts(compound_node_id);
        for (role, part) in parts {
            if !self.layout.projects(role) {
                continue; // l'ancrage dans un calque (D64) et l'octet d'une occurrence (D74) font l'identité, pas le profil
            }
            let mut current = part;
            loop {
                if current != head {
                    self.link(current, self.layout.families.stats, role, head, count)?;
                }
                match self.head(current) {
                    Some(current_head) => current = current_head,
                    None => break,
                }
            }
        }
        Ok(())
    }

    // dans impl Memory
    /// À quoi ça sert : les composés qui satisfont toutes les contraintes, et ne contiennent aucune paire interdite.
    /// Une contrainte (famille, rôle, nœud) veut dire « le candidat a l'arête (famille, rôle, nœud) dans sa table sortante » ;
    /// elle se lit dans la table entrante du nœud.
    ///
    /// Exemple (0 : la famille des structures de la base) : `matching(&[(0, 1, 56), (0, 60, 58)], &[])` rend `[61, 64]` ; `matching(&[(0, 59, 57)], &[])`
    /// rend `[61, 64]` (64 par le groupe 63) ; `matching(&[], &[])` rend `[]`.
    ///
    /// Ce qu'elle fait (D102) :
    ///   1. si `constraints` est vide, rend une liste vide ;
    ///   2. la contrainte de départ : celle dont l'estimation est la plus petite — la longueur de la tranche (famille, rôle) de la
    ///      table entrante du nœud, plus, en famille des structures, celle de sa tranche `kind` (le nombre de ses groupes) ;
    ///   3. sa liste de candidats, comme avant D102 : `self.sources(nœud, famille, rôle)`, plus, en famille des structures,
    ///      `self.sources(groupe, famille, rôle)` pour chaque groupe de `self.occurrences(nœud, kind)` ; triée, sans doublon ;
    ///   4. garde les candidats qui satisfont chaque autre contrainte, testée sur le candidat : il a l'arête (famille, rôle, nœud), ou
    ///      (en famille des structures) une arête (famille, rôle, g) vers un groupe g de tête le nœud (`g →kind→ nœud`) — c'est
    ///      l'appartenance à la liste de cette contrainte, lue par le miroir (une arête et son miroir sont écrits ensemble) ;
    ///   5. écarte ceux qui contiennent une paire de `forbidden` (`self.has(id, structure, rôle, partie)`) ;
    ///   6. rend la liste, triée par id : l'intersection, la même quelle que soit la contrainte de départ. En debug, elle est comparée
    ///      à `matching_by_lists` (la forme d'avant D102).
    pub fn matching(
        &self,
        constraints: &[(u8, NodeId, NodeId)],
        forbidden: &[(NodeId, NodeId)],
    ) -> Vec<NodeId> {
        if constraints.is_empty() {
            return Vec::new();
        }
        let (structure, kind) = (self.layout.families.structure, self.layout.kind);
        // D102 : seule la contrainte la plus petite (estimée par la longueur de ses tranches) construit sa liste ; les autres se testent
        // sur chaque candidat, arête par arête : la même intersection triée, sans lister les 57 842 événements d'un verbe-moyeu
        let slice_len = |node_id: NodeId, family: u8, role_node_id: NodeId| -> usize {
            self.r#in(node_id).map(|adjacency| adjacency.slice(Key::famrole(family, role_node_id)).count()).unwrap_or(0)
        };
        let estimate = |&(family, role_node_id, node_id): &(u8, NodeId, NodeId)| -> usize {
            slice_len(node_id, family, role_node_id) + if family == structure { slice_len(node_id, structure, kind) } else { 0 }
        };
        let base_index = (0..constraints.len()).min_by_key(|&index| estimate(&constraints[index])).unwrap();
        let (family, role_node_id, node_id) = constraints[base_index];
        let mut candidates = self.sources(node_id, family, role_node_id);
        if family == structure {
            for group in self.occurrences(node_id, kind) {
                candidates.extend_from_slice(&self.sources(group, family, role_node_id));
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        let satisfies = |candidate: NodeId, &(family, role_node_id, node_id): &(u8, NodeId, NodeId)| -> bool {
            self.has(candidate, family, role_node_id, node_id)
                || (family == structure
                    && self.out(candidate).is_some_and(|adjacency| {
                        adjacency.slice(Key::famrole(family, role_node_id)).any(|(key, _)| self.has(key.node, structure, kind, node_id))
                    }))
        };
        let result: Vec<NodeId> = candidates
            .into_iter()
            .filter(|&candidate| constraints.iter().enumerate().all(|(index, constraint)| index == base_index || satisfies(candidate, constraint)))
            .filter(|&id| !forbidden.iter().any(|&(role_node_id, node_id)| self.has(id, structure, role_node_id, node_id)))
            .collect();
        debug_assert_eq!(result, self.matching_by_lists(constraints, forbidden), "D102 : matching ≠ la forme par listes");
        result
    }

    // dans impl Memory
    /// matching_by_lists — À quoi ça sert : la forme d'avant D102, gardée comme référence (vérifiée en debug à chaque `matching`) :
    /// la liste complète de chaque contrainte, triée, sans doublon, puis l'intersection en partant de la plus courte.
    #[allow(dead_code)]
    pub(crate) fn matching_by_lists(
        &self,
        constraints: &[(u8, NodeId, NodeId)],
        forbidden: &[(NodeId, NodeId)],
    ) -> Vec<NodeId> {
        if constraints.is_empty() {
            return Vec::new();
        }
        let mut holder: Vec<Vec<NodeId>> = Vec::new();
        for &(family, role_node_id, node_id) in constraints {
            let mut candidates_list = self.sources(node_id, family, role_node_id);
            if family == self.layout.families.structure {
                for group in self.occurrences(node_id, self.layout.kind) {
                    candidates_list.extend_from_slice(&self.sources(group, family, role_node_id));
                }
            }
            candidates_list.sort_unstable();
            candidates_list.dedup();
            holder.push(candidates_list);
        }
        holder.sort_by_key(|candidates_list| candidates_list.len());
        let (smallest, others) = holder.split_first().unwrap();
        smallest
            .iter()
            .copied()
            .filter(|id| others.iter().all(|candidates_list| candidates_list.binary_search(id).is_ok()))
            .filter(|&id| {
                !forbidden
                    .iter()
                    .any(|&(role_node_id, node_id)| self.has(id, self.layout.families.structure, role_node_id, node_id))
            })
            .collect()
    }

    // dans impl Memory
    /// À quoi ça sert : « à quelle profondeur ce composé est-il enchâssé ? » 0 : un fait de premier plan ; 1 : une partie
    /// d'un fait ; et ainsi de suite. C'est ce qui distingue « la terre se réchauffe » (profondeur 0) de « des
    /// scientifiques croient que [la terre se réchauffe] » (la proposition intérieure : profondeur 1).
    ///
    /// Exemple : 71 donne 0 ; 70 donne 1 ; cat donne rien, ce n'est pas un composé.
    ///
    /// Ce qu'elle fait :
    ///   1. si le nœud n'est pas un composé (`is_compound`), rend rien ;
    ///   2. les contenants : les nœuds de la plage `family(self.layout.families.structure)` de sa table entrante (`r#in`),
    ///      c'est-à-dire les composés dont ce nœud est une partie, copiés dans un `Vec` ;
    ///   3. s'il n'y en a aucun, rend `Some(0)` : premier plan ;
    ///   4. sinon, rend 1 plus la plus petite profondeur parmi les contenants, par un appel récursif sur chacun (`filter_map`,
    ///      `min`). La récursion termine toujours : un contenant a été créé après ses parties, donc il a un id plus grand.
    pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
        if !self.is_compound(compound_node_id){
            return None
        }
        let container_node_ids: Vec<NodeId> = self
            .r#in(compound_node_id)?
            .family(self.layout.families.structure)
            .map(|(key, _)| key.node)
            .collect();
        if container_node_ids.is_empty() {
            return Some(0);
        }
        container_node_ids
            .iter()
            .filter_map(|&container_node_id| self.depth(container_node_id))
            .min()
            .map(|depth| depth + 1)
    }

    // dans impl Memory
    /// À quoi ça sert : séparer, parmi les parties, les qualificatifs (attribut, quantité, valeur, comparateur, contexte)
    /// des participants.
    ///
    /// Exemple : (70, les qualificatifs) donne (attribut, blue) ; (71, les qualificatifs) donne une liste vide.
    ///
    /// Ce qu'elle fait : prend `parts` et ne garde que les paires dont le rôle est dans la liste des rôles qualificatifs
    /// donnée.
    pub fn detours(&self, compound_node_id: NodeId, qualifier_role_node_ids: &[NodeId]) -> Vec<(NodeId, NodeId)> {
        self.parts(compound_node_id).iter().filter(|(role,_)| qualifier_role_node_ids.contains(role)).copied().collect()
    }

    // dans impl Memory
    /// À quoi ça sert : « ce composé contient-il exactement cette paire (rôle, partie) ? » `is_negated` (étape 4) est
    /// `has_part` avec (polarité, non).
    ///
    /// Exemple : (70, attribut, blue) donne vrai ; (70, attribut, red) donne faux.
    ///
    /// Ce qu'elle fait : prend la table sortante ; vrai si `get` sur la clé (`families.structure`, rôle, partie) rend une arête ; faux
    /// si le nœud n'existe pas.
    pub fn has_part(&self, compound_node_id: NodeId, role_node_id: NodeId, part_node_id: NodeId) -> bool {
        self.has(compound_node_id, self.layout.families.structure, role_node_id, part_node_id)
    }

    // dans impl Memory
    /// À quoi ça sert : « la partie à ce rôle ? » : `modality(e)` est `part` avec le rôle modalité, la valeur d'une
    /// quantité est `part` avec le rôle valeur. La première s'il y en a plusieurs.
    ///
    /// Exemple : (71, agent) donne cat ; (71, lieu) donne rien.
    ///
    /// Ce qu'elle fait : prend la table sortante ; prend la tranche (`families.structure`, rôle) ; rend le nœud de sa première arête.
    pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.out(compound_node_id)?
            .slice(Key::famrole(self.layout.families.structure, role_node_id))
            .next()
            .map(|(key, _)| key.node)
    }
}

impl Memory {
    // ════ étape 8 : les composés sans projection (les têtes peuvent vivre ailleurs : dans la base sous un calque) ════

    /// insert_compound_raw — À quoi ça sert : poser un composé sans projection.
    /// Exemple : dans un calque, `insert_compound_raw(90, &squelette de eat{cat, mouse}, 1)` écrit la tête et les deux parties de
    /// 90, mais pas `cat →agent→ eat` : la vue écrit elle-même la projection (`head_chains`), parce que la tête d'une partie peut
    /// vivre dans la base.
    /// Ce qu'elle fait : la tête du squelette (refus `NENode` s'il n'en a pas) ; refus `NENode` si le composé n'existe pas,
    /// `AlreadyCompound` s'il a déjà une tête ; `link` de l'arête (`self.layout.families.structure`, kind, tête) avec le compte,
    /// puis de chaque partie avec 1 ; l'empreinte dans `skeletons`, ou dans `collisions` si elle est déjà prise.
    pub(crate) fn insert_compound_raw(&mut self, compound_node_id: NodeId, skeleton: &Skeleton, count: Count) -> Result<(), MemoryError> {
        let head_node_id = skeleton.head(&self.layout).ok_or(MemoryError::NENode)?;
        if !self.exists(compound_node_id) {
            return Err(MemoryError::NENode);
        }
        if self.is_compound(compound_node_id) {
            return Err(MemoryError::AlreadyCompound);
        }
        let structure_family = self.layout.families.structure;
        self.link(compound_node_id, structure_family, self.layout.kind, head_node_id, count)?;
        for key in &skeleton.0 {
            if key.role() != self.layout.kind {
                self.link(compound_node_id, structure_family, key.role(), key.node, 1)?;
            }
        }
        let fingerprint = skeleton.fingerprint();
        match self.skeletons.entry(fingerprint) {
            std::collections::hash_map::Entry::Vacant(vacant) => {
                vacant.insert(compound_node_id);
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                self.collisions.entry(fingerprint).or_default().push(compound_node_id);
            }
        }
        Ok(())
    }

    /// bump_raw — À quoi ça sert : `+count` sur un composé, sans projection.
    /// Exemple : `bump_raw(90, 1)` : `compound_count(90)` passe de 1 à 2 ; les profils de cat et mouse ne bougent pas.
    /// Ce qu'elle fait : prend la tête (`head`, refus `NENode` si ce n'est pas un composé) ; `link` de
    /// (`self.layout.families.structure`, `self.layout.kind`, tête) avec `count`, seul.
    pub(crate) fn bump_raw(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let head_node_id = self.head(compound_node_id).ok_or(MemoryError::NENode)?;
        self.link(compound_node_id, self.layout.families.structure, self.layout.kind, head_node_id, count)
    }
}

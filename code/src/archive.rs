//! L'échelle (étape 8, D17) : la forme archivée de `Takalaya`, ouverte par mmap et lue EN PLACE. Rien n'est reconstruit : le
//! fichier est mappé en mémoire, rkyv lit les octets tels quels. 100 000 événements : `load` = 40 ms et 60 Mo de RAM ;
//! `ArchivedView::open` < 1 ms, la RAM est le cache du système.
use crate::memory::{ArchivedAdj, ArchivedMemory, ArchivedNodeStore, Edge, Families, Key};
use crate::{ArchivedTakalaya, Count, NodeId, Takalaya, TakalayaError};
use rkyv::rend::u32_le;
use rustc_hash::FxHashMap;
use std::path::Path;

/// Au-delà de cette taille, l'ouverture ne valide plus les octets (la validation coûte ~0,3 ms par Mo) ; `check` le fait à la demande.
const VALIDATED_UP_TO: usize = 64 << 20;

/// Une vue archivée : le fichier mappé, et l'accès rkyv dedans. Le pointeur vit tant que la map vit : ils sont dans la même struct.
pub struct ArchivedView {
    _mapping: memmap2::Mmap,
    root_ptr: *const ArchivedTakalaya,
}

impl ArchivedView {
    /// open — À quoi ça sert : ouvrir une base sauvée sans la charger.
    /// Exemple (T8.12) : un fichier de 100 000 événements s'ouvre en moins de 1 ms ; un fichier absent rend `Err(Io(…))` ; un
    /// fichier de 23 octets de texte rend `Err(Corrupt(…))`, pas une panique (T8.13).
    /// Ce qu'elle fait : ouvre le fichier ; le mappe en mémoire (`Mmap::map`, un bloc `unsafe` : le fichier ne doit pas être modifié
    /// pendant qu'on le lit). Deux gardes, sinon `Corrupt` : la map doit être au moins aussi longue que la racine archivée (sinon
    /// `access_unchecked` panique au lieu d'échouer), et son adresse doit être un multiple de 16. Puis la racine : par
    /// `rkyv::access`, qui valide tout, si le fichier fait au plus 64 Mio ; par `access_unchecked`, sans validation, au-delà.
    /// Piège de syntaxe : on lie d'abord la référence dans une variable typée, puis on la convertit en pointeur brut.
    pub fn open(path: &Path) -> Result<ArchivedView, TakalayaError> {
        let file = std::fs::File::open(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mapping = unsafe { memmap2::Mmap::map(&file) }.map_err(|error| TakalayaError::Io(error.to_string()))?;
        if mapping.len() < size_of::<ArchivedTakalaya>() || !(mapping.as_ptr() as usize).is_multiple_of(16) {
            return Err(TakalayaError::Corrupt("fichier trop court ou non aligné".into()));
        }
        let root: &ArchivedTakalaya = if mapping.len() <= VALIDATED_UP_TO {
            rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&mapping[..]).map_err(|error| TakalayaError::Corrupt(error.to_string()))?
        } else {
            unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&mapping[..]) }
        };
        let root_ptr = root as *const ArchivedTakalaya;
        Ok(ArchivedView { _mapping: mapping, root_ptr })
    }

    /// check — À quoi ça sert : la validation complète, à la demande : une fois après un `save`, pas à chaque ouverture.
    /// Exemple : `ArchivedView::check(&chemin)` rend `Ok(())` sur un fichier écrit par `save` ; sur un fichier tronqué, `Err(Corrupt)`.
    /// Ce qu'elle fait : lit tout le fichier dans un tampon aligné, appelle `rkyv::access` (la vérification complète des octets),
    /// rend rien de plus.
    pub fn check(path: &Path) -> Result<(), TakalayaError> {
        let raw_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(&raw_bytes);
        rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&aligned_bytes)
            .map(|_| ())
            .map_err(|error| TakalayaError::Corrupt(error.to_string()))
    }

    /// root — À quoi ça sert : la racine archivée, d'où partent toutes les lectures.
    /// Exemple : `self.root().lang` est le numéro archivé de la langue des textes.
    /// Ce qu'elle fait : rend `unsafe { &*self.root_ptr }` : le pointeur vit tant que la map vit, et ils sont dans la même struct.
    fn root(&self) -> &ArchivedTakalaya {
        unsafe { &*self.root_ptr }
    }

    /// memory — Ce qu'elle fait : rend `&self.root().memory`, la mémoire archivée.
    fn memory(&self) -> &ArchivedMemory {
        &self.root().memory
    }

    /// families — À quoi ça sert : les familles de la base archivée, lues dans le fichier (D58).
    /// Exemple : une base sauvée avec `stats: 1` rend `stats: 1`.
    /// Ce qu'elle fait : recopie les quatre champs de `layout.families` archivé dans un `Families` : un `u8` archivé est un `u8`.
    fn families(&self) -> Families {
        let archived = &self.memory().layout.families;
        Families { structure: archived.structure, stats: archived.stats, nature: archived.nature, derived: archived.derived }
    }

    /// node_out — À quoi ça sert : la table sortante archivée d'un nœud.
    /// Exemple : `node_out(guitare)` rend sa table ; `node_out(0)` rend rien.
    /// Ce qu'elle fait : rien pour l'id 0 ; dans un magasin archivé dense, la case à cet index ; dans un creux, l'entrée de la table
    /// archivée (la clé convertie en `u32_le`).
    fn node_out(&self, node_id: NodeId) -> Option<&ArchivedAdj<Edge>> {
        if node_id == 0 {
            return None;
        }
        match &self.memory().nodes {
            ArchivedNodeStore::Dense(nodes) => nodes.get(node_id as usize).map(|node| &node.out),
            ArchivedNodeStore::Sparse(nodes) => nodes.get(&u32_le::from_native(node_id)).map(|node| &node.out),
        }
    }

    /// get — À quoi ça sert : une lecture ponctuelle : le compte d'une clé dans la table d'un nœud.
    /// Exemple : `get(guitare, Key::new(1, assoc, corde))` rend `Some(12 400)`.
    /// Ce qu'elle fait : dans un `Small` archivé, une recherche binaire qui compare la paire (`famrole`, `node`) de chaque entrée,
    /// reconvertie en natif, à celle de la clé (un tuple archivé est un `ArchivedTuple2` : champs `.0` et `.1`, pas de motif) ; dans
    /// un `Large` archivé, un parcours (l'arbre archivé n'a pas de recherche par clé native).
    fn get(&self, node_id: NodeId, key: Key) -> Option<Count> {
        let adjacency = self.node_out(node_id)?;
        match adjacency {
            ArchivedAdj::Small(entries) => entries
                .binary_search_by(|entry| (entry.0.famrole.to_native(), entry.0.node.to_native()).cmp(&(key.famrole, key.node)))
                .ok()
                .map(|index| entries[index].1.count.to_native()),
            ArchivedAdj::Large(map) => map
                .iter()
                .find(|(archived_key, _)| archived_key.famrole.to_native() == key.famrole && archived_key.node.to_native() == key.node)
                .map(|(_, edge)| edge.count.to_native()),
        }
    }

    /// iter — À quoi ça sert : parcourir une table archivée en valeurs natives.
    /// Exemple : sur la table de guitare, `(Key { famrole: 1‖assoc, node: corde }, 12 400)`.
    /// Ce qu'elle fait : chaque entrée archivée reconvertie en une `Key` native et un compte natif, dans une boîte d'itérateur (les
    /// deux variantes donnent deux types d'itérateurs).
    fn iter<'a>(&'a self, adjacency: &'a ArchivedAdj<Edge>) -> Box<dyn Iterator<Item = (Key, Count)> + 'a> {
        match adjacency {
            ArchivedAdj::Small(entries) => Box::new(
                entries.iter().map(|entry| (Key { famrole: entry.0.famrole.to_native(), node: entry.0.node.to_native() }, entry.1.count.to_native())),
            ),
            ArchivedAdj::Large(map) => Box::new(
                map.iter()
                    .map(|(archived_key, edge)| (Key { famrole: archived_key.famrole.to_native(), node: archived_key.node.to_native() }, edge.count.to_native())),
            ),
        }
    }

    /// weight — À quoi ça sert : le compte d'un lien, lu dans l'archive.
    /// Exemple : `weight(guitare, assoc, corde)` rend `Some(12 400)`, comme la base vivante (T8.12).
    /// Ce qu'elle fait : rend `self.get(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))`.
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.get(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))
    }

    /// weight_all — À quoi ça sert : le compte d'un lien, tous rôles additionnés, lu dans l'archive.
    /// Exemple : `weight_all(guitare, corde)` rend `Some(12 400)` ; vers une cible sans lien, rien.
    /// Ce qu'elle fait : parcourt `iter` de la table sortante ; somme les comptes des clés de la famille comptée dont la cible est
    /// demandée ; rien s'il n'y en a aucune.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        let adjacency = self.node_out(source_node_id)?;
        let stats_family = self.families().stats;
        let mut sum = 0;
        let mut found = false;
        for (key, count) in self.iter(adjacency) {
            if key.family() == stats_family && key.node == target_node_id {
                sum += count;
                found = true;
            }
        }
        found.then_some(sum)
    }

    /// links_all — À quoi ça sert : les cibles d'un nœud, tous rôles additionnés, lues dans l'archive.
    /// Exemple : `links_all(guitare)` contient `(corde, 12 400)`.
    /// Ce qu'elle fait : une table de cible vers somme, remplie par les clés de la famille comptée ; rendue en liste (non triée :
    /// l'appelant trie).
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.node_out(source_node_id) else {
            return Vec::new();
        };
        let stats_family = self.families().stats;
        let mut sums: FxHashMap<NodeId, Count> = FxHashMap::default();
        for (key, count) in self.iter(adjacency) {
            if key.family() == stats_family {
                *sums.entry(key.node).or_insert(0) += count;
            }
        }
        sums.into_iter().collect()
    }

    /// compound_count — À quoi ça sert : combien de fois un composé a été lu, dans l'archive.
    /// Exemple : `compound_count(90)` rend `Some(2)`.
    /// Ce qu'elle fait : le compte de la première entrée de `iter` dont le `famrole` vaut (`families.structure`, kind archivé).
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        let adjacency = self.node_out(compound_node_id)?;
        let kind_famrole = Key::famrole(self.families().structure, self.memory().layout.kind.to_native());
        self.iter(adjacency).find(|(key, _)| key.famrole == kind_famrole).map(|(_, count)| count)
    }

    /// name — À quoi ça sert : le nom d'une notion, lu dans l'archive, sans reconstruire `Symbols` (T8.12 : identique à la base
    /// vivante, D55).
    /// Exemple : `name(corde)` rend « corde » ; `name(agent)` rend « agent » (sa seule étiquette, dans le vocabulaire).
    /// Ce qu'elle fait : lit le numéro de la langue des textes dans le champ `lang` de la racine archivée ; prend la liste
    /// `of_notion` archivée de la notion (rien si elle manque) ; y cherche la première paire dont la langue est ce numéro, sinon
    /// prend la première paire ; rend le texte de l'étiquette `.1` dans la langue `.0`.
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        let root = self.root();
        let text_lang_id = root.lang.to_native();
        let labels = root.symbols.of_notion.get(&u32_le::from_native(node_id))?;
        let label_ref = labels.iter().find(|label_ref| label_ref.0.to_native() == text_lang_id).or_else(|| labels.first())?;
        let (lang_id, label_id) = (label_ref.0.to_native(), label_ref.1.to_native());
        Some(&root.symbols.langs[lang_id as usize].labels[label_id as usize].text)
    }

    /// id — À quoi ça sert : l'id d'un mot de la langue des textes, lu dans l'archive.
    /// Exemple : `id("corde")` rend l'id de corde ; `id("inconnu")` rend rien.
    /// Ce qu'elle fait : prend la langue archivée à l'index `lang` (rien si elle manque) ; cherche la chaîne dans son `by_string`
    /// archivé par `get_with` (une table archivée ne se consulte pas avec `get` : il faut lui donner la clé et une fonction de
    /// comparaison entre la clé cherchée et une clé archivée) ; rend la première notion de la liste `denotes` de cette étiquette.
    pub fn id(&self, text: &str) -> Option<NodeId> {
        let root = self.root();
        let language = root.symbols.langs.get(root.lang.to_native() as usize)?;
        let label_id = language.by_string.get_with(text, |query, archived_key| &**archived_key == query)?;
        language.labels[label_id.to_native() as usize].denotes.first().map(|entry| entry.0.to_native())
    }
}

impl Takalaya {
    /// open_or_rebuild — À quoi ça sert : ouvrir le cache archivé, ou, s'il est absent ou illisible, le refaire depuis le canonique.
    /// Exemple : un fichier écrit par une version précédente que `open` refuse : il est rechargé par `load`, réécrit par `save`, et
    /// rouvert.
    /// Ce qu'elle fait : si `ArchivedView::open(path)` réussit, le rend ; sinon `Takalaya::load(path)?`, puis `save(path)?`, puis rend
    /// `ArchivedView::open(path)`.
    pub fn open_or_rebuild(path: &Path) -> Result<ArchivedView, TakalayaError> {
        match ArchivedView::open(path) {
            Ok(view) => Ok(view),
            Err(_) => {
                let takalaya = Takalaya::load(path)?;
                takalaya.save(path)?;
                ArchivedView::open(path)
            }
        }
    }
}

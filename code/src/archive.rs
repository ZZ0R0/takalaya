//! L'échelle (étape 8, D17) : la forme archivée de `Takalaya`, ouverte par mmap et lue EN PLACE.
use crate::memory::{ArchivedAdj, ArchivedMemory, ArchivedNodeStore, Edge, Families, Key};
use crate::reserved::KIND;
use crate::{ArchivedTakalaya, Count, NodeId, Takalaya, TakalayaError};
use rkyv::rend::u32_le;
use std::path::Path;

/// Une vue archivée : le fichier mappé, et l'accès rkyv dedans — rien n'est reconstruit.
pub struct ArchivedView {
    _mapping: memmap2::Mmap,
    root_ptr: *const ArchivedTakalaya,
}

impl ArchivedView {
    /// mmap + `access` (validé jusqu'à 64 Mio) ou `access_unchecked` au-delà ; `check()` valide à la demande.
    pub fn open(path: &Path) -> Result<ArchivedView, TakalayaError> {
        let file = std::fs::File::open(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mapping = unsafe { memmap2::Mmap::map(&file) }.map_err(|error| TakalayaError::Io(error.to_string()))?;
        // PIÈGE : `access_unchecked` PANIQUE si le tampon est plus court que la racine — la garde est obligatoire.
        if mapping.len() < core::mem::size_of::<ArchivedTakalaya>() || !(mapping.as_ptr() as usize).is_multiple_of(16) {
            return Err(TakalayaError::Corrupt("fichier trop court ou non aligné".into()));
        }
        // PIÈGE de syntaxe : « unsafe { … } as T » ne se parse pas — on lie d'abord la référence.
        let root: &ArchivedTakalaya = if mapping.len() <= 64 << 20 {
            rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&mapping[..]).map_err(|error| TakalayaError::Corrupt(error.to_string()))?
        } else {
            unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&mapping[..]) }
        };
        let root_ptr = root as *const ArchivedTakalaya;
        Ok(ArchivedView { _mapping: mapping, root_ptr })
    }
    /// La validation complète (bytecheck) — ~0,3 ms/Mo : une fois après un `save`, pas à chaque ouverture.
    pub fn check(path: &Path) -> Result<(), TakalayaError> {
        let raw_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(&raw_bytes);
        rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&aligned_bytes).map(|_| ()).map_err(|error| TakalayaError::Corrupt(error.to_string()))
    }
    fn root(&self) -> &ArchivedTakalaya {
        unsafe { &*self.root_ptr }
    }
    fn memory(&self) -> &ArchivedMemory {
        &self.root().memory
    }
    /// Les familles de la base archivée (D58), lues dans le fichier : un `u8` archivé est un `u8`.
    fn families(&self) -> Families {
        let archived_families = &self.memory().layout.families;
        Families { structure: archived_families.structure, stats: archived_families.stats, nature: archived_families.nature, derived: archived_families.derived }
    }
    fn node_out(&self, node_id: NodeId) -> Option<&ArchivedAdj<Edge>> {
        if node_id == 0 {
            return None;
        }
        match &self.memory().nodes {
            ArchivedNodeStore::Dense(nodes) => nodes.get(node_id as usize).map(|node| &node.out),
            ArchivedNodeStore::Sparse(map) => map.get(&u32_le::from_native(node_id)).map(|node| &node.out),
        }
    }
    /// Une lecture ponctuelle dans l'archive : recherche binaire dans la tranche archivée.
    /// rkyv archive un tuple en `ArchivedTuple2` : `.0` / `.1`, pas de motif `(a, b)`.
    fn get(&self, node_id: NodeId, key: Key) -> Option<Count> {
        let adjacency = self.node_out(node_id)?;
        match adjacency {
            ArchivedAdj::Small(entries) => entries
                .binary_search_by(|entry| (entry.0.famrole.to_native(), entry.0.node.to_native()).cmp(&(key.famrole, key.node)))
                .ok()
                .map(|index| entries[index].1.count.to_native()),
            ArchivedAdj::Large(map) => map.iter().find(|(archived_key, _)| archived_key.famrole.to_native() == key.famrole && archived_key.node.to_native() == key.node).map(|(_, edge)| edge.count.to_native()),
        }
    }
    fn iter<'a>(&'a self, adjacency: &'a ArchivedAdj<Edge>) -> Box<dyn Iterator<Item = (Key, Count)> + 'a> {
        match adjacency {
            ArchivedAdj::Small(entries) => Box::new(entries.iter().map(|entry| (Key { famrole: entry.0.famrole.to_native(), node: entry.0.node.to_native() }, entry.1.count.to_native()))),
            ArchivedAdj::Large(map) => Box::new(map.iter().map(|(archived_key, edge)| (Key { famrole: archived_key.famrole.to_native(), node: archived_key.node.to_native() }, edge.count.to_native()))),
        }
    }
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.get(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))
    }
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
        if found { Some(sum) } else { None }
    }
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.node_out(source_node_id) else { return Vec::new() };
        let stats_family = self.families().stats;
        let mut sums: rustc_hash::FxHashMap<NodeId, Count> = rustc_hash::FxHashMap::default();
        for (key, count) in self.iter(adjacency) {
            if key.family() == stats_family {
                *sums.entry(key.node).or_insert(0) += count;
            }
        }
        sums.into_iter().collect()
    }
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        let adjacency = self.node_out(compound_node_id)?;
        let kind_famrole = Key::famrole(self.families().structure, KIND);
        self.iter(adjacency).find(|(key, _)| key.famrole == kind_famrole).map(|(_, count)| count)
    }
    /// Le nom d'un nœud, lu dans les symboles archivés : son étiquette dans la langue des textes,
    /// sinon sa première étiquette (D55 — la même règle que la façade).
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        let root = self.root();
        let text_lang_id = root.lang.to_native();
        let labels = root.symbols.of_notion.get(&u32_le::from_native(node_id))?;
        let label_ref = labels.iter().find(|label_ref| label_ref.0.to_native() == text_lang_id).or_else(|| labels.first())?;
        let (lang_id, label_id) = (label_ref.0.to_native(), label_ref.1.to_native());
        Some(&root.symbols.langs[lang_id as usize].labels[label_id as usize].text)
    }
    /// L'id d'un mot (la langue des textes), par la porte archivée — sans reconstruction.
    pub fn id(&self, text: &str) -> Option<NodeId> {
        let root = self.root();
        let language = root.symbols.langs.get(root.lang.to_native() as usize)?;
        let label_id = language.by_string.get_with(text, |query, archived_key| &**archived_key == query)?;
        language.labels[label_id.to_native() as usize].denotes.first().map(|entry| entry.0.to_native())
    }
}

impl Takalaya {
    /// Ouvrir le cache archivé, ou — absent / illisible — recharger le canonique et le réécrire.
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

// ── A6 : la génération durable — une enveloppe identifiée et versionnée, publiée atomiquement.
// `save`/`load` restent le fichier de travail CRU (l'archive mmap le lit ; D18 bis A). L'enveloppe
// ajoute : un type (magic), une version, une génération, la longueur du corps et son empreinte —
// tout est vérifié AVANT d'exposer la base ; l'écriture passe par un fichier voisin + `fsync` + `rename`,
// pour qu'une coupure laisse toujours soit l'ancienne génération, soit la nouvelle entière.

/// Le type du fichier : « TAKALA1 » (8 octets, complété par un NUL). La première enveloppe identifiée de ce format.
pub const ENVELOPE_MAGIC: [u8; 8] = *b"TAKALA1\0";
/// La version du format d'enveloppe. Un fichier d'une autre version est un fichier ancien : refusé.
pub const ENVELOPE_VERSION: u32 = 1;
/// Longueur de l'en-tête : magic (8) + version (4) + génération (8) + longueur du corps (8) + empreinte (8).
pub const ENVELOPE_HEADER_LEN: usize = 36;

/// L'empreinte du corps : FxHash, déterministe entre processus (pas de `RandomState`).
fn envelope_checksum(payload: &[u8]) -> u64 {
    use rustc_hash::FxHasher;
    use std::hash::Hasher;
    let mut hasher = FxHasher::default();
    hasher.write(payload);
    hasher.finish()
}

fn corrupt(reason: String) -> TakalayaError {
    TakalayaError::Corrupt(reason)
}

impl Takalaya {
    /// Écrire la base comme une NOUVELLE génération : corps rkyv sous enveloppe, dans un fichier voisin
    /// temporaire, synchronisé sur disque, puis publié par `rename` (atomique sur les systèmes de fichiers usuels).
    /// Une coupure avant la publication laisse le fichier précédent intact ; après, la génération est entière.
    pub fn save_durable(&self, path: &Path, generation: u64) -> Result<(), TakalayaError> {
        let payload = rkyv::to_bytes::<rkyv::rancor::Error>(self).map_err(|error| corrupt(error.to_string()))?;
        let mut file_bytes = Vec::with_capacity(ENVELOPE_HEADER_LEN + payload.len());
        file_bytes.extend_from_slice(&ENVELOPE_MAGIC);
        file_bytes.extend_from_slice(&ENVELOPE_VERSION.to_le_bytes());
        file_bytes.extend_from_slice(&generation.to_le_bytes());
        file_bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        file_bytes.extend_from_slice(&envelope_checksum(&payload).to_le_bytes());
        file_bytes.extend_from_slice(&payload);
        // le fichier temporaire vit DANS le même répertoire : le `rename` final reste atomique
        let temporary_path = path.with_extension(format!("rkyv.{}.tmp", std::process::id()));
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary_path).map_err(|error| TakalayaError::Io(error.to_string()))?;
            file.write_all(&file_bytes).map_err(|error| TakalayaError::Io(error.to_string()))?;
            file.sync_all().map_err(|error| TakalayaError::Io(error.to_string()))?;
        }
        std::fs::rename(&temporary_path, path).map_err(|error| {
            std::fs::remove_file(&temporary_path).ok();
            TakalayaError::Io(error.to_string())
        })
    }

    /// Lire l'en-tête d'une génération durable et le valider TOUT ENTIER (type, version, longueur, empreinte)
    /// avant de désérialiser quoi que ce soit ; rend la génération annoncée.
    pub fn durable_generation(path: &Path) -> Result<u64, TakalayaError> {
        let file_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        Self::validate_envelope(&file_bytes)?;
        Ok(u64::from_le_bytes(file_bytes[12..20].try_into().unwrap()))
    }

    /// Recharger une génération durable : en-tête validé (type, version, longueur, empreinte), puis le corps rkyv.
    /// Un fichier tronqué, d'un autre format ou d'une version antérieure est refusé AVANT d'exposer la base.
    pub fn load_durable(path: &Path) -> Result<Takalaya, TakalayaError> {
        let file_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        Self::validate_envelope(&file_bytes)?;
        let payload = &file_bytes[ENVELOPE_HEADER_LEN..];
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(payload);
        rkyv::from_bytes::<Takalaya, rkyv::rancor::Error>(&aligned_bytes).map_err(|error| corrupt(error.to_string()))
    }

    /// Le contrôle d'en-tête : magic, version, longueur exacte du corps, empreinte Fx du corps.
    fn validate_envelope(file_bytes: &[u8]) -> Result<(), TakalayaError> {
        if file_bytes.len() < ENVELOPE_HEADER_LEN {
            return Err(corrupt("fichier durable trop court pour son en-tête".into()));
        }
        if file_bytes[..8] != ENVELOPE_MAGIC {
            return Err(corrupt("ce n'est pas un fichier durable takalaya".into()));
        }
        let version = u32::from_le_bytes(file_bytes[8..12].try_into().unwrap());
        if version != ENVELOPE_VERSION {
            return Err(corrupt(format!("version d'enveloppe inconnue : {version}")));
        }
        let payload_len = u64::from_le_bytes(file_bytes[20..28].try_into().unwrap()) as usize;
        let checksum = u64::from_le_bytes(file_bytes[28..36].try_into().unwrap());
        if file_bytes.len() != ENVELOPE_HEADER_LEN + payload_len {
            return Err(corrupt("longueur annoncée et longueur réelle du fichier diffèrent".into()));
        }
        let payload = &file_bytes[ENVELOPE_HEADER_LEN..];
        if envelope_checksum(payload) != checksum {
            return Err(corrupt("l'empreinte du corps ne correspond pas".into()));
        }
        Ok(())
    }
}
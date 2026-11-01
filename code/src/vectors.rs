//! Le vecteur d'un nœud (D147, plan de fusion F1) : chaque nœud peut porter `d` nombres en demi-précision (f16), rangés dans un fichier
//! À CÔTÉ de la base (`<base>.rkyv.vecteurs`), jamais dans le `.rkyv` (le format de la base ne change pas : toute archive existante se
//! lit telle quelle, avec ou sans vecteurs).
//!
//! Deux niveaux : (a) le **vecteur de base** d'un nœud, dans ce fichier — lu en mmap par `Archive` / `Archives`, chargé en mémoire avec
//! `Takalaya::load`, écrit par lots (`vectors_set`), sauvé par `Takalaya::save` ; (b) le **vecteur d'activation** d'une tâche, posé dans
//! une version (`version_vectors_set`, dans `version.rs` et `archive_version.rs`) : il suit `rewind_version` / `rewind_to`, disparaît
//! au `fold_into` sauf si on le garde.
//!
//! Le fichier `TKVEC01` : un en-tête de 32 octets (`TKVEC01`, d, n lignes, nombre de lignes présentes, zéros), une carte de présence
//! (un bit par ligne, arrondie à 16 octets), puis la table dense `n × d` f16 petit-boutiens (une ligne absente est à zéro). Dense, donc
//! déterministe : deux écritures des mêmes vecteurs donnent le même fichier, octet pour octet ; et 1 M de nœuds × d = 128 pèsent
//! 256 Mo + 128 Ko. La conversion f32 ↔ f16 est écrite ici (arrondi au plus près, pair en cas d'égalité), sans dépendance.
use crate::{NodeId, TakalayaError};
use std::path::{Path, PathBuf};

/// Les 8 octets qui ouvrent un fichier de vecteurs : `TKVEC01` (7 lettres) suivi d'un octet nul.
pub const VECTORS_MAGIC: &[u8; 8] = b"TKVEC01\0";
/// La taille de l'en-tête : magie (8), d (4), n (4), présents (4), réservé (12).
const HEADER_LEN: usize = 32;
/// La plus grande dimension acceptée (le plan prévoit 64 à 256 ; un test en prend 4).
pub const MAX_DIMENSION: u32 = 4096;

/// vectors_path — À quoi ça sert : le chemin du fichier de vecteurs d'une base, dérivé du sien.
/// Exemple : `vectors_path("…/code-stdlib.rkyv")` rend `…/code-stdlib.rkyv.vecteurs`. Ce qu'elle fait : le chemin plus `.vecteurs`.
pub fn vectors_path(base_path: &Path) -> PathBuf {
    let mut name = base_path.as_os_str().to_owned();
    name.push(".vecteurs");
    PathBuf::from(name)
}

/// check_dimension — Ce qu'elle fait : `BadVectorDimension` si d vaut 0 ou dépasse `MAX_DIMENSION`.
pub fn check_dimension(dimension: u32) -> Result<(), TakalayaError> {
    if dimension == 0 || dimension > MAX_DIMENSION { Err(TakalayaError::BadVectorDimension(dimension)) } else { Ok(()) }
}

/// f32_to_f16 — À quoi ça sert : écrire un nombre en demi-précision (2 octets), ce que le fichier range.
/// Exemple : `f32_to_f16(1.0)` rend `0x3C00` ; `f32_to_f16(-2.5)` rend `0xC100` ; `f32_to_f16(1e-8)` rend `0` (en dessous du plus petit
/// dénormalisé) ; `f32_to_f16(70000.0)` rend `0x7C00` (l'infini : au-delà de 65 504).
/// Ce qu'elle fait : la conversion IEEE 754 binary32 → binary16, arrondi au plus près, pair en cas d'égalité ; un NaN reste un NaN.
pub fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xFF) as i32;
    let mantissa = bits & 0x7F_FFFF;
    if exponent == 0xFF {
        // infini ou NaN
        return sign | 0x7C00 | if mantissa != 0 { 0x200 } else { 0 };
    }
    let unbiased = exponent - 127 + 15;
    if unbiased >= 0x1F {
        return sign | 0x7C00; // déborde : l'infini
    }
    if unbiased <= 0 {
        // dénormalisé en f16 (ou zéro) : la mantisse avec son 1 implicite, décalée
        if unbiased < -10 {
            return sign;
        }
        let full = mantissa | 0x80_0000;
        let shift = (14 - unbiased) as u32;
        let half = full >> shift;
        let remainder = full & ((1 << shift) - 1);
        let halfway = 1 << (shift - 1);
        let rounded = if remainder > halfway || (remainder == halfway && (half & 1) == 1) { half + 1 } else { half };
        return sign | rounded as u16;
    }
    let half = ((unbiased as u32) << 10) | (mantissa >> 13);
    let remainder = mantissa & 0x1FFF;
    let rounded = if remainder > 0x1000 || (remainder == 0x1000 && (half & 1) == 1) { half + 1 } else { half };
    sign | rounded as u16 // un dépassement de la mantisse porte sur l'exposant : c'est l'arrondi voulu (et 65 520 → l'infini)
}

/// f16_to_f32 — À quoi ça sert : relire un nombre du fichier. Exemple : `f16_to_f32(0x3C00)` rend `1.0` ; `f16_to_f32(0x0001)` rend
/// `5.96e-8` ; `f16_to_f32(f32_to_f16(x))` est `x` à 3 chiffres près. Ce qu'elle fait : la conversion binary16 → binary32, exacte.
pub fn f16_to_f32(half: u16) -> f32 {
    let sign = ((half & 0x8000) as u32) << 16;
    let exponent = ((half >> 10) & 0x1F) as u32;
    let mantissa = (half & 0x3FF) as u32;
    let bits = if exponent == 0 {
        if mantissa == 0 {
            sign
        } else {
            // dénormalisé : normaliser
            let shift = mantissa.leading_zeros() - 21; // 21 = 32 − 11 : le nombre de zéros de tête d'une mantisse de 10 bits pleine
            let normalized = (mantissa << (shift + 1)) & 0x3FF;
            sign | ((113 - shift) << 23) | (normalized << 13)
        }
    } else if exponent == 0x1F {
        sign | 0x7F80_0000 | (mantissa << 13)
    } else {
        sign | ((exponent + 112) << 23) | (mantissa << 13)
    };
    f32::from_bits(bits)
}

/// to_f16 — Ce qu'elle fait : une liste de f32 en f16. Exemple : `[1.0, 0.5]` → `[0x3C00, 0x3800]`.
pub fn to_f16(values: &[f32]) -> Vec<u16> {
    values.iter().map(|&value| f32_to_f16(value)).collect()
}

/// f16_table — Ce qu'elle fait : les 65 536 valeurs f32 des f16, calculées une fois (256 Ko) : la relecture d'une matrice devient une
/// consultation par indice (T11.78 : 2 000 × 128 valeurs converties en ~1 ms par le calcul, ~0,1 ms par la table).
fn f16_table() -> &'static [f32] {
    static TABLE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| (0..=u16::MAX).map(f16_to_f32).collect())
}

/// to_f32 — Ce qu'elle fait : une liste de f16 en f32, par la table.
pub fn to_f32(halves: &[u16]) -> Vec<f32> {
    let table = f16_table();
    halves.iter().map(|&half| table[half as usize]).collect()
}

/// check_shape — À quoi ça sert : le refus commun des écritures par lots : la matrice doit avoir exactement `ids × d` valeurs.
/// Exemple : 3 ids, d = 4, 12 valeurs : passe ; 11 valeurs : `VectorShape { ids: 3, values: 11 }`.
pub fn check_shape(id_count: usize, value_count: usize, dimension: u32) -> Result<(), TakalayaError> {
    if value_count != id_count * dimension as usize { Err(TakalayaError::VectorShape { ids: id_count, values: value_count }) } else { Ok(()) }
}

/// infer_dimension — À quoi ça sert : la dimension d'une matrice donnée sans sa forme (`vectors_set(ids, matrice)` sur une base sans
/// vecteurs : d est fixé par ce premier lot). Exemple : 3 ids, 384 valeurs → 128 ; 3 ids, 385 valeurs → `VectorShape`.
/// Ce qu'elle fait : la division exacte, puis `check_dimension`.
pub fn infer_dimension(id_count: usize, value_count: usize) -> Result<u32, TakalayaError> {
    if id_count == 0 || !value_count.is_multiple_of(id_count) {
        return Err(TakalayaError::VectorShape { ids: id_count, values: value_count });
    }
    let dimension = (value_count / id_count) as u32;
    check_dimension(dimension)?;
    Ok(dimension)
}

/// bitmap_len — Ce qu'elle fait : la taille de la carte de présence pour `rows` lignes : un bit par ligne, arrondie à 16 octets (la table
/// qui suit commence sur un multiple de 16).
fn bitmap_len(rows: u32) -> usize {
    (rows as usize).div_ceil(8).div_ceil(16) * 16
}

/// write_header — Ce qu'elle fait : les 32 octets de l'en-tête.
fn write_header(bytes: &mut [u8], dimension: u32, rows: u32, present: u32) {
    bytes[..8].copy_from_slice(VECTORS_MAGIC);
    bytes[8..12].copy_from_slice(&dimension.to_le_bytes());
    bytes[12..16].copy_from_slice(&rows.to_le_bytes());
    bytes[16..20].copy_from_slice(&present.to_le_bytes());
    bytes[20..HEADER_LEN].fill(0);
}

/// read_header — Ce qu'elle fait : (d, n, présents) d'un en-tête, ou `Corrupt` (magie, dimension, longueur du fichier).
fn read_header(bytes: &[u8], path: &Path) -> Result<(u32, u32, u32), TakalayaError> {
    let corrupt = |why: &str| TakalayaError::Corrupt(format!("fichier de vecteurs illisible ({why}) : {}", path.display()));
    if bytes.len() < HEADER_LEN || &bytes[..8] != VECTORS_MAGIC {
        return Err(corrupt("en-tête"));
    }
    let dimension = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let rows = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let present = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    check_dimension(dimension).map_err(|_| corrupt("dimension"))?;
    let expected = HEADER_LEN + bitmap_len(rows) + rows as usize * dimension as usize * 2;
    if bytes.len() != expected {
        return Err(corrupt("longueur"));
    }
    Ok((dimension, rows, present))
}

// ═══════════════════════════════════ la table en mémoire (la base chargée) ═══════════════════════════════════

/// Les vecteurs d'une base chargée : la table dense `n × d` f16 et la carte de présence, en mémoire ; sauvée à côté de la base par
/// `Takalaya::save`, relue par `Takalaya::load`. Grandit avec les ids (`set` au-delà de `rows` agrandit la table).
#[derive(Clone, Debug, PartialEq)]
pub struct Vectors {
    dimension: u32,
    rows: u32,
    present: Vec<u8>,
    data: Vec<u16>,
}

impl Vectors {
    /// new — Exemple : `Vectors::new(128)` : aucune ligne ; `Vectors::new(0)` est refusé (`BadVectorDimension`). Ce qu'elle fait : la
    /// dimension vérifiée, deux tableaux vides.
    pub fn new(dimension: u32) -> Result<Vectors, TakalayaError> {
        check_dimension(dimension)?;
        Ok(Vectors { dimension, rows: 0, present: Vec::new(), data: Vec::new() })
    }

    /// dimension — Exemple : 128. Ce qu'elle fait : `self.dimension`.
    pub fn dimension(&self) -> u32 {
        self.dimension
    }

    /// rows — Ce qu'elle fait : le nombre de lignes de la table (le plus grand id écrit + 1), présentes ou non.
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// count — Exemple : 3 après trois `set` d'ids distincts. Ce qu'elle fait : le nombre de bits levés dans la carte.
    pub fn count(&self) -> usize {
        self.present.iter().map(|byte| byte.count_ones() as usize).sum()
    }

    /// has — Exemple : vrai après `set(id, …)`, faux pour un id jamais écrit ou au-delà. Ce qu'elle fait : le bit de la carte.
    pub fn has(&self, node_id: NodeId) -> bool {
        node_id < self.rows && (self.present[node_id as usize / 8] >> (node_id % 8)) & 1 == 1
    }

    /// get — Exemple : `get(id)` rend les d f16 écrits ; un nœud sans vecteur rend rien. Ce qu'elle fait : la tranche de la ligne si
    /// le bit est levé.
    pub fn get(&self, node_id: NodeId) -> Option<&[u16]> {
        if !self.has(node_id) {
            return None;
        }
        let start = node_id as usize * self.dimension as usize;
        Some(&self.data[start..start + self.dimension as usize])
    }

    /// grow_to — Ce qu'elle fait : la table agrandie (lignes à zéro, bits à 0) jusqu'à `rows` lignes.
    fn grow_to(&mut self, rows: u32) {
        if rows <= self.rows {
            return;
        }
        self.rows = rows;
        self.present.resize((rows as usize).div_ceil(8), 0);
        self.data.resize(rows as usize * self.dimension as usize, 0);
    }

    /// set — Exemple : `set(501, &vecteur)` ; une ligne déjà écrite est remplacée ; un vecteur d'une autre longueur rend
    /// `VectorDimension`. Ce qu'elle fait : agrandit s'il faut, copie la ligne, lève le bit.
    pub fn set(&mut self, node_id: NodeId, values: &[u16]) -> Result<(), TakalayaError> {
        if values.len() != self.dimension as usize {
            return Err(TakalayaError::VectorDimension { expected: self.dimension, got: values.len() as u32 });
        }
        self.grow_to(node_id + 1);
        let start = node_id as usize * self.dimension as usize;
        self.data[start..start + values.len()].copy_from_slice(values);
        self.present[node_id as usize / 8] |= 1 << (node_id % 8);
        Ok(())
    }

    /// set_many — À quoi ça sert : l'écriture par lots : `ids` lignes d'un coup, depuis une matrice aplatie (ligne par ligne).
    /// Exemple : `set_many(&[501, 502], &matrice_2×d)` ; `VectorShape` si la matrice n'a pas `2 × d` valeurs.
    /// Ce qu'elle fait : la forme vérifiée, puis `set` par ligne.
    pub fn set_many(&mut self, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        check_shape(node_ids.len(), values.len(), self.dimension)?;
        let dimension = self.dimension as usize;
        for (index, &node_id) in node_ids.iter().enumerate() {
            self.set(node_id, &values[index * dimension..(index + 1) * dimension])?;
        }
        Ok(())
    }

    /// get_many — À quoi ça sert : la lecture par lots : une matrice `ids × d` et le masque de présence (une ligne absente est à zéro).
    /// Exemple : `get_many(&[501, 999])` sur une base où 999 n'a pas de vecteur : (la ligne de 501 puis d zéros, `[true, false]`).
    /// Ce qu'elle fait : par id, `get` copié ou des zéros.
    pub fn get_many(&self, node_ids: &[NodeId]) -> (Vec<u16>, Vec<bool>) {
        let dimension = self.dimension as usize;
        let mut matrix = vec![0u16; node_ids.len() * dimension];
        let mut mask = vec![false; node_ids.len()];
        for (index, &node_id) in node_ids.iter().enumerate() {
            if let Some(row) = self.get(node_id) {
                matrix[index * dimension..(index + 1) * dimension].copy_from_slice(row);
                mask[index] = true;
            }
        }
        (matrix, mask)
    }

    /// remove — Exemple : après `remove(id)`, `has(id)` est faux. Ce qu'elle fait : le bit baissé, la ligne remise à zéro (le fichier
    /// reste déterministe).
    pub fn remove(&mut self, node_id: NodeId) {
        if self.has(node_id) {
            self.present[node_id as usize / 8] &= !(1 << (node_id % 8));
            let start = node_id as usize * self.dimension as usize;
            self.data[start..start + self.dimension as usize].fill(0);
        }
    }

    /// to_bytes — Ce qu'elle fait : le fichier entier en mémoire (en-tête, carte, table) avec au moins `rows` lignes (les lignes au-delà de
    /// la table sont à zéro, absentes) : ce que `save` écrit. `Takalaya::save` demande `allocated()` lignes, pour que le fichier ait la
    /// même forme que celui que l'archive écrit en place (une ligne par id alloué).
    pub fn to_bytes(&self, rows: u32) -> Vec<u8> {
        let rows = rows.max(self.rows);
        let bitmap_len = bitmap_len(rows);
        let mut bytes = vec![0u8; HEADER_LEN + bitmap_len + rows as usize * self.dimension as usize * 2];
        write_header(&mut bytes, self.dimension, rows, self.count() as u32);
        bytes[HEADER_LEN..HEADER_LEN + self.present.len()].copy_from_slice(&self.present);
        let (table, _) = bytes[HEADER_LEN + bitmap_len..].as_chunks_mut::<2>();
        for (chunk, &half) in table.iter_mut().zip(&self.data) {
            *chunk = half.to_le_bytes();
        }
        bytes
    }

    /// save — Exemple : `save("…/base.rkyv.vecteurs", allocated)` : 256 Mo pour 1 M de lignes de d = 128 ; deux sauvegardes des mêmes
    /// vecteurs donnent le même fichier. Ce qu'elle fait : `to_bytes(rows)` écrit d'un coup ; une erreur d'écriture rend `Io`.
    pub fn save(&self, path: &Path, rows: u32) -> Result<(), TakalayaError> {
        std::fs::write(path, self.to_bytes(rows)).map_err(|error| TakalayaError::Io(error.to_string()))
    }

    /// open — Exemple : `Vectors::open(chemin)` relit la table entière ; un fichier absent rend `Io`, un fichier qui ne commence pas
    /// par `TKVEC01` ou dont la longueur ne correspond pas à (d, n) rend `Corrupt`. Ce qu'elle fait : l'inverse de `to_bytes`.
    pub fn open(path: &Path) -> Result<Vectors, TakalayaError> {
        let bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let (dimension, rows, _) = read_header(&bytes, path)?;
        let bitmap_len = bitmap_len(rows);
        let present = bytes[HEADER_LEN..HEADER_LEN + (rows as usize).div_ceil(8)].to_vec();
        let data = bytes[HEADER_LEN + bitmap_len..].as_chunks::<2>().0.iter().map(|chunk| u16::from_le_bytes(*chunk)).collect();
        Ok(Vectors { dimension, rows, present, data })
    }
}

// ═══════════════════════════════════ le fichier mappé (l'archive) ═══════════════════════════════════

/// Le fichier de vecteurs d'une archive, mappé en mémoire et lu en place : rien n'est chargé, la lecture d'une ligne est une copie de
/// `d × 2` octets depuis la map. Écrit par `VectorsFile::write` (le fichier est créé ou modifié en place, puis rouvert par l'archive).
pub struct VectorsFile {
    mapping: memmap2::Mmap,
    dimension: u32,
    rows: u32,
    present: u32,
}

impl VectorsFile {
    /// open — Exemple : `VectorsFile::open("code-stdlib.rkyv.vecteurs")` en ~20 µs (le fichier est mappé, pas lu) ; un fichier absent rend
    /// `Io`, un en-tête faux ou une longueur qui ne correspond pas rend `Corrupt`. Ce qu'elle fait : la map, puis `read_header`.
    pub fn open(path: &Path) -> Result<VectorsFile, TakalayaError> {
        let file = std::fs::File::open(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mapping = unsafe { memmap2::Mmap::map(&file) }.map_err(|error| TakalayaError::Io(error.to_string()))?;
        let (dimension, rows, present) = read_header(&mapping, path)?;
        Ok(VectorsFile { mapping, dimension, rows, present })
    }

    /// dimension — Ce qu'elle fait : d, lu dans l'en-tête.
    pub fn dimension(&self) -> u32 {
        self.dimension
    }

    /// rows — Ce qu'elle fait : le nombre de lignes du fichier.
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// count — Ce qu'elle fait : le nombre de lignes présentes, lu dans l'en-tête (tenu à jour par `write`).
    pub fn count(&self) -> usize {
        self.present as usize
    }

    /// has — Ce qu'elle fait : le bit de la carte, lu dans la map.
    pub fn has(&self, node_id: NodeId) -> bool {
        node_id < self.rows && (self.mapping[HEADER_LEN + node_id as usize / 8] >> (node_id % 8)) & 1 == 1
    }

    /// row_offset — Ce qu'elle fait : l'octet où commence la ligne d'un id.
    fn row_offset(&self, node_id: NodeId) -> usize {
        HEADER_LEN + bitmap_len(self.rows) + node_id as usize * self.dimension as usize * 2
    }

    /// get — Exemple : les d f16 d'un nœud, copiés depuis la map ; rien pour un nœud sans vecteur. Ce qu'elle fait : `has`, puis la
    /// ligne relue en petit-boutien.
    pub fn get(&self, node_id: NodeId) -> Option<Vec<u16>> {
        if !self.has(node_id) {
            return None;
        }
        let start = self.row_offset(node_id);
        let row = &self.mapping[start..start + self.dimension as usize * 2];
        Some(row.as_chunks::<2>().0.iter().map(|chunk| u16::from_le_bytes(*chunk)).collect())
    }

    /// get_many — À quoi ça sert : la lecture par lots (la cible : 2 000 lignes de d = 128 en moins d'une milliseconde).
    /// Exemple : `get_many(&[501, 999])` : (la ligne de 501 puis d zéros, `[true, false]`). Ce qu'elle fait : par id, la ligne copiée
    /// depuis la map si son bit est levé, sinon des zéros.
    pub fn get_many(&self, node_ids: &[NodeId]) -> (Vec<u16>, Vec<bool>) {
        let dimension = self.dimension as usize;
        let mut matrix = vec![0u16; node_ids.len() * dimension];
        let mut mask = vec![false; node_ids.len()];
        for (index, &node_id) in node_ids.iter().enumerate() {
            if !self.has(node_id) {
                continue;
            }
            let start = self.row_offset(node_id);
            let row = &self.mapping[start..start + dimension * 2];
            for (slot, chunk) in matrix[index * dimension..(index + 1) * dimension].iter_mut().zip(row.as_chunks::<2>().0) {
                *slot = u16::from_le_bytes(*chunk);
            }
            mask[index] = true;
        }
        (matrix, mask)
    }

    /// write — À quoi ça sert : écrire des lignes dans le fichier d'une archive, en place : le fichier est créé (dense, `rows` lignes à
    /// zéro) s'il n'existe pas, sinon rouvert en écriture ; les lignes données sont copiées, leurs bits levés, le compte de l'en-tête
    /// refait. L'archive rouvre le fichier à la lecture suivante.
    /// Exemple : `write(chemin, 1 004 502, 128, &ids, &matrice)` sur `code-stdlib` : un fichier de 257 Mo ; le même appel deux fois
    /// donne les mêmes octets. Refus : un id au-delà de `rows` (`Memory(NENode)` : l'archive ne grandit pas), une dimension qui n'est
    /// pas celle du fichier existant (`VectorDimension`), une matrice de la mauvaise forme (`VectorShape`).
    /// Ce qu'elle fait : la forme vérifiée ; le fichier créé ou son en-tête relu ; une map en écriture ; les lignes et les bits ; le
    /// compte ; `flush`.
    pub fn write(path: &Path, rows: u32, dimension: u32, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        check_dimension(dimension)?;
        check_shape(node_ids.len(), values.len(), dimension)?;
        if node_ids.iter().any(|&node_id| node_id >= rows) {
            return Err(crate::memory::MemoryError::NENode.into()); // l'archive ne grandit pas : un id au-delà n'existe pas
        }
        let io = |error: std::io::Error| TakalayaError::Io(error.to_string());
        let length = HEADER_LEN + bitmap_len(rows) + rows as usize * dimension as usize * 2;
        let file = match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(file) => {
                let existing = file.metadata().map_err(io)?.len() as usize;
                if existing != length {
                    // un fichier d'une autre taille (écrit quand la base avait moins d'ids) : relu entier, agrandi, réécrit
                    drop(file);
                    let mut vectors = Vectors::open(path)?;
                    if vectors.dimension() != dimension {
                        return Err(TakalayaError::VectorDimension { expected: vectors.dimension(), got: dimension });
                    }
                    vectors.set_many(node_ids, values)?;
                    return vectors.save(path, rows);
                }
                file
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(path).map_err(io)?;
                file.set_len(length as u64).map_err(io)?;
                let mut header = [0u8; HEADER_LEN];
                write_header(&mut header, dimension, rows, 0);
                use std::io::Write as _;
                (&file).write_all(&header).map_err(io)?;
                file
            }
            Err(error) => return Err(io(error)),
        };
        let mut mapping = unsafe { memmap2::MmapMut::map_mut(&file) }.map_err(io)?;
        let (file_dimension, file_rows, _) = read_header(&mapping, path)?;
        if file_dimension != dimension {
            return Err(TakalayaError::VectorDimension { expected: file_dimension, got: dimension });
        }
        if file_rows != rows {
            return Err(TakalayaError::Corrupt(format!("fichier de vecteurs de {file_rows} lignes, {rows} attendues : {}", path.display())));
        }
        let table_start = HEADER_LEN + bitmap_len(rows);
        let d = dimension as usize;
        for (index, &node_id) in node_ids.iter().enumerate() {
            let start = table_start + node_id as usize * d * 2;
            for (chunk, &half) in mapping[start..start + d * 2].as_chunks_mut::<2>().0.iter_mut().zip(&values[index * d..(index + 1) * d]) {
                *chunk = half.to_le_bytes();
            }
            mapping[HEADER_LEN + node_id as usize / 8] |= 1 << (node_id % 8);
        }
        let present: u32 = mapping[HEADER_LEN..HEADER_LEN + (rows as usize).div_ceil(8)].iter().map(|byte| byte.count_ones()).sum();
        mapping[16..20].copy_from_slice(&present.to_le_bytes());
        mapping.flush().map_err(io)
    }
}

// ═══════════════════════════════════ les vecteurs d'activation d'une version ═══════════════════════════════════

/// Les vecteurs d'activation posés par une version (D147 b) : par étape gelée puis l'ouvert, nœud → ligne ; la dimension est celle de la
/// base si elle a des vecteurs, sinon celle du premier lot écrit dans la version.
#[derive(Clone, Debug, Default)]
pub struct VersionVectors {
    pub(crate) dimension: Option<u32>,
    pub(crate) frozen: Vec<rustc_hash::FxHashMap<NodeId, Vec<u16>>>,
    pub(crate) open: rustc_hash::FxHashMap<NodeId, Vec<u16>>,
}

impl VersionVectors {
    /// dimension_for — Ce qu'elle fait : la dimension qui vaut pour une écriture : celle de la base, sinon celle déjà fixée par la
    /// version, sinon celle inférée du lot (qui fixe alors la version).
    pub(crate) fn dimension_for(&mut self, base_dimension: Option<u32>, id_count: usize, value_count: usize) -> Result<u32, TakalayaError> {
        let dimension = match base_dimension.or(self.dimension) {
            Some(dimension) => dimension,
            None => infer_dimension(id_count, value_count)?,
        };
        check_shape(id_count, value_count, dimension)?;
        self.dimension = Some(dimension);
        Ok(dimension)
    }

    /// set_many — Ce qu'elle fait : les lignes dans l'ouvert (une ligne déjà écrite dans l'ouvert est remplacée).
    pub(crate) fn set_many(&mut self, node_ids: &[NodeId], values: &[u16], dimension: u32) {
        let d = dimension as usize;
        for (index, &node_id) in node_ids.iter().enumerate() {
            self.open.insert(node_id, values[index * d..(index + 1) * d].to_vec());
        }
    }

    /// get — Ce qu'elle fait : la ligne d'un nœud dans l'ouvert, sinon dans les gelés du plus récent au plus ancien ; rien si la version
    /// ne l'a pas écrite (l'appelant lit alors la base).
    pub(crate) fn get(&self, node_id: NodeId) -> Option<&[u16]> {
        self.open.get(&node_id).or_else(|| self.frozen.iter().rev().find_map(|step| step.get(&node_id))).map(|row| row.as_slice())
    }

    /// commit — Ce qu'elle fait : l'ouvert gelé (poussé même vide, pour rester aligné avec les étapes de la version : l'appelant ne
    /// pousse que si la version gèle une étape).
    pub(crate) fn commit(&mut self) {
        let open = std::mem::take(&mut self.open);
        self.frozen.push(open);
    }

    /// rewind — Ce qu'elle fait : l'ouvert vidé.
    pub(crate) fn rewind(&mut self) {
        self.open.clear();
    }

    /// rewind_to — Ce qu'elle fait : les gelés tronqués à `step`, l'ouvert vidé.
    pub(crate) fn rewind_to(&mut self, step: usize) {
        self.frozen.truncate(step);
        self.open.clear();
    }

    /// all — Ce qu'elle fait : toutes les lignes de la version, du plus ancien au plus récent (la dernière écriture d'un nœud gagne) :
    /// ce que `fold_into(…, keep_vectors)` verse dans la base.
    pub(crate) fn all(&self) -> rustc_hash::FxHashMap<NodeId, Vec<u16>> {
        let mut rows: rustc_hash::FxHashMap<NodeId, Vec<u16>> = rustc_hash::FxHashMap::default();
        for step in self.frozen.iter().chain(std::iter::once(&self.open)) {
            for (&node_id, row) in step {
                rows.insert(node_id, row.clone());
            }
        }
        rows
    }
}

/// get_many_over — À quoi ça sert : la lecture par lots à travers une version : l'activation si la version l'a, sinon la base.
/// Exemple : la version a écrit 501 ; `get_many_over(&version, |id| base.get(id), &[501, 502, 999], 128)` rend la ligne de la version pour
/// 501, celle de la base pour 502, des zéros et `false` pour 999.
/// Ce qu'elle fait : par id, `version.get` puis `base_get` ; des zéros sinon.
pub fn get_many_over(version: &VersionVectors, base_get: impl Fn(NodeId) -> Option<Vec<u16>>, node_ids: &[NodeId], dimension: u32) -> (Vec<u16>, Vec<bool>) {
    let d = dimension as usize;
    let mut matrix = vec![0u16; node_ids.len() * d];
    let mut mask = vec![false; node_ids.len()];
    for (index, &node_id) in node_ids.iter().enumerate() {
        let row: Option<Vec<u16>> = match version.get(node_id) {
            Some(row) => Some(row.to_vec()),
            None => base_get(node_id),
        };
        if let Some(row) = row
            && row.len() == d
        {
            matrix[index * d..(index + 1) * d].copy_from_slice(&row);
            mask[index] = true;
        }
    }
    (matrix, mask)
}

// ═══════════════════════════════════ la façade, l'archive, les archives ═══════════════════════════════════

impl crate::Takalaya {
    /// vector_dimension — Exemple : `Some(128)` après un premier `vectors_set` de d = 128 ; rien sur une base sans vecteurs.
    /// Ce qu'elle fait : la dimension de la table, si elle existe.
    pub fn vector_dimension(&self) -> Option<u32> {
        self.vectors.as_ref().map(Vectors::dimension)
    }

    /// vectors_count — Exemple : 3 après trois nœuds écrits. Ce qu'elle fait : le nombre de nœuds qui ont un vecteur.
    pub fn vectors_count(&self) -> usize {
        self.vectors.as_ref().map(Vectors::count).unwrap_or(0)
    }

    /// vector_has — Ce qu'elle fait : vrai si ce nœud a un vecteur de base.
    pub fn vector_has(&self, node_id: NodeId) -> bool {
        self.vectors.as_ref().is_some_and(|vectors| vectors.has(node_id))
    }

    /// vectors_set — À quoi ça sert (D147) : écrire les vecteurs de base de N nœuds en un lot, depuis une matrice aplatie de f32 (ligne
    /// par ligne) ; la première écriture fixe d (64 à 256 dans le plan).
    /// Exemple : `vectors_set(&[army, dam], &matrice_2×128)` ; puis `vectors_set(&[cat], &vecteur_de_64)` est refusé (`VectorShape` :
    /// 64 valeurs pour 1 id de d = 128) ; un id inexistant est refusé (`Memory(NENode)`), sans rien écrire.
    /// Ce qu'elle fait : les nœuds existent ; d (celle de la table, sinon inférée) ; f32 → f16 ; `Vectors::set_many`.
    pub fn vectors_set(&mut self, node_ids: &[NodeId], values: &[f32]) -> Result<(), TakalayaError> {
        self.vectors_set_f16(node_ids, &to_f16(values))
    }

    /// vectors_set_f16 — Ce qu'elle fait : `vectors_set` avec des f16 déjà convertis (ce que le pont reçoit d'un tableau `float16`).
    pub fn vectors_set_f16(&mut self, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        if let Some(&missing) = node_ids.iter().find(|&&node_id| !self.memory.exists(node_id)) {
            let _ = missing;
            return Err(crate::memory::MemoryError::NENode.into());
        }
        let dimension = match &self.vectors {
            Some(vectors) => vectors.dimension(),
            None => infer_dimension(node_ids.len(), values.len())?,
        };
        check_shape(node_ids.len(), values.len(), dimension)?;
        let vectors = match &mut self.vectors {
            Some(vectors) => vectors,
            None => self.vectors.insert(Vectors::new(dimension)?),
        };
        vectors.set_many(node_ids, values)
    }

    /// vectors_get — À quoi ça sert (D147) : lire les vecteurs de N nœuds en un lot : une matrice `N × d` de f32 et le masque de présence.
    /// Exemple : `vectors_get(&[army, 999])` rend (la ligne d'army puis d zéros, `[true, false]`) ; sur une base sans vecteurs, (une
    /// matrice vide, `[false, false]`). Ce qu'elle fait : `Vectors::get_many`, f16 → f32.
    pub fn vectors_get(&self, node_ids: &[NodeId]) -> (Vec<f32>, Vec<bool>) {
        let (halves, mask) = self.vectors_get_f16(node_ids);
        (to_f32(&halves), mask)
    }

    /// vectors_get_f16 — Ce qu'elle fait : `vectors_get` sans conversion (les f16 bruts, pour un tableau `float16`).
    pub fn vectors_get_f16(&self, node_ids: &[NodeId]) -> (Vec<u16>, Vec<bool>) {
        match &self.vectors {
            Some(vectors) => vectors.get_many(node_ids),
            None => (Vec::new(), vec![false; node_ids.len()]),
        }
    }

    /// vectors_remove — Ce qu'elle fait : retire le vecteur de base d'un nœud (rien s'il n'en a pas).
    pub fn vectors_remove(&mut self, node_id: NodeId) {
        if let Some(vectors) = &mut self.vectors {
            vectors.remove(node_id);
        }
    }
}

/// L'état des vecteurs d'une archive : pas encore cherchés sur le disque, absents, ou le fichier mappé (partagé : une lecture clone
/// l'`Arc` et relâche le verrou).
pub enum VectorsSlot {
    Unknown,
    Absent,
    Loaded(std::sync::Arc<VectorsFile>),
}

impl crate::archive::ArchivedView {
    /// vectors_path — Exemple : `…/code-stdlib.rkyv.vecteurs`. Ce qu'elle fait : `vectors_path` du chemin ouvert.
    pub fn vectors_path(&self) -> PathBuf {
        vectors_path(&self.path)
    }

    /// vectors_file — Ce qu'elle fait : le fichier de vecteurs mappé, ouvert à la première demande (`Unknown` → `Loaded` ou `Absent`) ;
    /// rien s'il n'existe pas. Un fichier présent mais illisible est traité comme absent (le rapport le dit : `vectors_check`).
    fn vectors_file(&self) -> Option<std::sync::Arc<VectorsFile>> {
        let mut slot = self.vectors.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let VectorsSlot::Unknown = &*slot {
            *slot = match VectorsFile::open(&self.vectors_path()) {
                Ok(file) => VectorsSlot::Loaded(std::sync::Arc::new(file)),
                Err(_) => VectorsSlot::Absent,
            };
        }
        match &*slot {
            VectorsSlot::Loaded(file) => Some(file.clone()),
            _ => None,
        }
    }

    /// vectors_check — Ce qu'elle fait : `Ok(())` si le fichier de vecteurs existe et se lit, sinon l'erreur (`Io` absent, `Corrupt`).
    pub fn vectors_check(&self) -> Result<(), TakalayaError> {
        VectorsFile::open(&self.vectors_path()).map(|_| ())
    }

    /// vector_dimension — Exemple : `Some(128)` quand `code-stdlib.rkyv.vecteurs` existe ; rien sinon. Ce qu'elle fait : l'en-tête.
    pub fn vector_dimension(&self) -> Option<u32> {
        self.vectors_file().map(|file| file.dimension())
    }

    /// vectors_count — Ce qu'elle fait : le nombre de lignes présentes (l'en-tête), 0 sans fichier.
    pub fn vectors_count(&self) -> usize {
        self.vectors_file().map(|file| file.count()).unwrap_or(0)
    }

    /// vector_has — Ce qu'elle fait : vrai si ce nœud a une ligne dans le fichier.
    pub fn vector_has(&self, node_id: NodeId) -> bool {
        self.vectors_file().is_some_and(|file| file.has(node_id))
    }

    /// vectors_get — À quoi ça sert (D147) : lire N vecteurs dans le fichier mappé, sans charger la base : sur `code-stdlib.rkyv`, 2 000
    /// lignes de d = 128 (chiffre dans le rapport). Exemple : `vectors_get(&[501, 999])` rend (la ligne de 501 puis d zéros,
    /// `[true, false]`) ; sans fichier, (une matrice vide, tout faux). Ce qu'elle fait : `VectorsFile::get_many`, f16 → f32.
    pub fn vectors_get(&self, node_ids: &[NodeId]) -> (Vec<f32>, Vec<bool>) {
        let (halves, mask) = self.vectors_get_f16(node_ids);
        (to_f32(&halves), mask)
    }

    /// vectors_get_f16 — Ce qu'elle fait : les f16 bruts.
    pub fn vectors_get_f16(&self, node_ids: &[NodeId]) -> (Vec<u16>, Vec<bool>) {
        match self.vectors_file() {
            Some(file) => file.get_many(node_ids),
            None => (Vec::new(), vec![false; node_ids.len()]),
        }
    }

    /// vectors_set — À quoi ça sert (D147) : écrire N vecteurs dans le fichier de l'archive, en place (créé à la première écriture, avec
    /// une ligne par id alloué de la base) ; la base `.rkyv` n'est pas touchée.
    /// Exemple : `vectors_set(&ids, &matrice)` sur `code-stdlib.rkyv` écrit `code-stdlib.rkyv.vecteurs` (257 Mo pour d = 128), puis
    /// `vectors_get(&ids)` les relit ; un id inexistant est refusé (`Memory(NENode)`), une autre dimension que celle du fichier
    /// (`VectorDimension`). Ce qu'elle fait : les nœuds existent ; d (celle du fichier, sinon inférée) ; `VectorsFile::write` ; le
    /// fichier sera rouvert à la lecture suivante.
    pub fn vectors_set(&self, node_ids: &[NodeId], values: &[f32]) -> Result<(), TakalayaError> {
        self.vectors_set_f16(node_ids, &to_f16(values))
    }

    /// vectors_set_f16 — Ce qu'elle fait : `vectors_set` avec des f16 déjà convertis.
    pub fn vectors_set_f16(&self, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        if node_ids.iter().any(|&node_id| !self.memory().exists(node_id)) {
            return Err(crate::memory::MemoryError::NENode.into());
        }
        let dimension = match self.vectors_file() {
            Some(file) => file.dimension(),
            None => infer_dimension(node_ids.len(), values.len())?,
        };
        check_shape(node_ids.len(), values.len(), dimension)?;
        let mut slot = self.vectors.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *slot = VectorsSlot::Unknown; // la map en lecture est lâchée avant l'écriture, rouverte à la prochaine lecture
        VectorsFile::write(&self.vectors_path(), self.allocated(), dimension, node_ids, values)
    }
}

impl crate::archive::Archives {
    /// vector_dimension — Ce qu'elle fait : la dimension de la première base qui a des vecteurs.
    pub fn vector_dimension(&self) -> Option<u32> {
        (0..self.base_count()).find_map(|base_index| self.view(base_index)?.vector_dimension())
    }

    /// vectors_get — À quoi ça sert (D147) : les vecteurs de nœuds de plusieurs bases, en ids globaux, chacun lu dans son fichier.
    /// Exemple : `vectors_get(&[3 << 40 | 501, 900])` : la ligne de 501 dans la base 3, celle de 900 dans la base 0 ; une base sans
    /// fichier rend `false` pour ses nœuds ; deux bases de dimensions différentes rendent `VectorDimension`.
    /// Ce qu'elle fait : d = celle de la première base qui en a ; par id, `home` puis la ligne de sa base.
    pub fn vectors_get(&self, global_ids: &[u64]) -> Result<(Vec<f32>, Vec<bool>), TakalayaError> {
        let Some(dimension) = self.vector_dimension() else { return Ok((Vec::new(), vec![false; global_ids.len()])) };
        let d = dimension as usize;
        let mut matrix = vec![0f32; global_ids.len() * d];
        let mut mask = vec![false; global_ids.len()];
        for (index, &global_id) in global_ids.iter().enumerate() {
            let Some((_, view, local_id)) = self.home(global_id) else { continue };
            let Some(file) = view.vectors_file() else { continue };
            if file.dimension() != dimension {
                return Err(TakalayaError::VectorDimension { expected: dimension, got: file.dimension() });
            }
            if let Some(row) = file.get(local_id) {
                let table = f16_table();
                for (slot, half) in matrix[index * d..(index + 1) * d].iter_mut().zip(row) {
                    *slot = table[half as usize];
                }
                mask[index] = true;
            }
        }
        Ok((matrix, mask))
    }

    /// vectors_set — Ce qu'elle fait (D147) : chaque ligne écrite dans le fichier de la base de son id (`ArchivedView::vectors_set`), base
    /// par base ; un id hors des bases est refusé (`Memory(NENode)`).
    pub fn vectors_set(&self, global_ids: &[u64], values: &[f32]) -> Result<(), TakalayaError> {
        let dimension = match self.vector_dimension() {
            Some(dimension) => dimension,
            None => infer_dimension(global_ids.len(), values.len())?,
        };
        check_shape(global_ids.len(), values.len(), dimension)?;
        let d = dimension as usize;
        let halves = to_f16(values);
        let mut per_base: Vec<(Vec<NodeId>, Vec<u16>)> = (0..self.base_count()).map(|_| (Vec::new(), Vec::new())).collect();
        for (index, &global_id) in global_ids.iter().enumerate() {
            let Some((base_index, _, local_id)) = self.home(global_id) else { return Err(crate::memory::MemoryError::NENode.into()) };
            per_base[base_index].0.push(local_id);
            per_base[base_index].1.extend_from_slice(&halves[index * d..(index + 1) * d]);
        }
        for (base_index, (node_ids, rows)) in per_base.into_iter().enumerate() {
            if !node_ids.is_empty() {
                self.view(base_index).expect("une base par indice").vectors_set_f16(&node_ids, &rows)?;
            }
        }
        Ok(())
    }
}

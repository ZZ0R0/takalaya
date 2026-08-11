# bytemuck — réinterpréter des octets sans copie

> **À lire en premier** parmi les bibliothèques : c'est le plus simple, et il te
> suffit pour toute la persistance de l'étape 1. rkyv (cours 01) ne devient utile
> qu'après.

---

## 1. Le problème qu'il résout

Ton CSR, c'est trois tableaux : `Vec<u32>` (debuts), `Vec<u32>` (voisins),
`Vec<f32>` (poids). Pour les écrire sur disque, il faut les transformer en octets
(`&[u8]`). Pour les relire, l'inverse.

Un `u32`, c'est déjà 4 octets en mémoire. Un `Vec<u32>` de mille éléments, c'est
4000 octets contigus. **On voudrait juste les prendre tels quels**, sans les
convertir un par un.

C'est exactement ce que fait bytemuck : **réinterpréter** un `&[u32]` comme un
`&[u8]` (et inverse), **sans copier**, sans conversion. Les mêmes octets, vus
différemment.

---

## 2. Installation

```toml
[dependencies]
bytemuck = "1"
```

---

## 3. Les deux fonctions dont tu as besoin

### Écrire : d'un tableau typé vers des octets

```rust
use bytemuck;

let debuts: Vec<u32> = vec![0, 2, 5, 5];

// cast_slice : &[u32] → &[u8], zéro copie
let octets: &[u8] = bytemuck::cast_slice(&debuts);

// octets fait 4 × 4 = 16 octets, prêts à écrire dans un fichier
std::fs::write("debuts.bin", octets).unwrap();
```

### Relire : des octets vers un tableau typé

```rust
let octets: Vec<u8> = std::fs::read("debuts.bin").unwrap();

// cast_slice : &[u8] → &[u32]
let debuts: &[u32] = bytemuck::cast_slice(&octets);
// debuts == [0, 2, 5, 5]
```

C'est tout. Deux fonctions, `cast_slice` dans un sens et dans l'autre.

---

## 4. Écrire tout ton CSR — l'exemple complet

```rust
use std::io::Write;

fn ecrire_csr(debuts: &[u32], voisins: &[u32], poids: &[f32], chemin: &str)
    -> std::io::Result<()>
{
    let mut f = std::fs::File::create(chemin)?;

    // 1. écrire les longueurs d'abord (pour savoir découper à la relecture)
    let n_debuts = debuts.len() as u64;
    let n_voisins = voisins.len() as u64;
    f.write_all(bytemuck::bytes_of(&n_debuts))?;   // bytes_of : un seul u64 → octets
    f.write_all(bytemuck::bytes_of(&n_voisins))?;

    // 2. écrire les trois tableaux, bruts
    f.write_all(bytemuck::cast_slice(debuts))?;
    f.write_all(bytemuck::cast_slice(voisins))?;
    f.write_all(bytemuck::cast_slice(poids))?;
    Ok(())
}
```

Note `bytes_of` (un seul élément) vs `cast_slice` (un tableau). Tu écris d'abord
**les tailles**, puis les données — sinon à la relecture tu ne saurais pas où
finit un tableau et où commence le suivant.

---

## 5. Relire ton CSR

```rust
fn lire_csr(chemin: &str) -> std::io::Result<(Vec<u32>, Vec<u32>, Vec<f32>)> {
    let octets = std::fs::read(chemin)?;
    let mut pos = 0;

    // 1. relire les deux longueurs (8 octets chacune)
    let n_debuts = u64::from_le_bytes(octets[0..8].try_into().unwrap()) as usize;
    let n_voisins = u64::from_le_bytes(octets[8..16].try_into().unwrap()) as usize;
    pos = 16;

    // 2. découper et convertir chaque tableau
    let debuts: Vec<u32> =
        bytemuck::cast_slice(&octets[pos..pos + n_debuts * 4]).to_vec();
    pos += n_debuts * 4;

    let voisins: Vec<u32> =
        bytemuck::cast_slice(&octets[pos..pos + n_voisins * 4]).to_vec();
    pos += n_voisins * 4;

    let poids: Vec<f32> =
        bytemuck::cast_slice(&octets[pos..pos + n_voisins * 4]).to_vec();

    Ok((debuts, voisins, poids))
}
```

`.to_vec()` copie la tranche dans un `Vec` possédé. Sans lui, tu aurais une
référence dans `octets`, qui disparaît en fin de fonction. (Avec mmap — cours 02 —
on évite même cette copie.)

**C'est ta brique B6 (persistance), version niveau 0.** Elle satisfait les tests
T1.11 et T1.21.

---

## 6. Le piège : l'ordre des octets (endianness)

`from_le_bytes` = « little-endian ». Un `u32` peut être rangé en mémoire dans deux
ordres d'octets selon la machine. `cast_slice` utilise l'ordre **natif** de ta
machine. Tant que tu écris et relis **sur la même machine**, aucun problème.

Si un jour tu partages un fichier entre machines d'architectures différentes
(rare), il faut fixer l'ordre explicitement (`to_le_bytes`/`from_le_bytes`
partout). Pour takalaya, en local, ignore ça — mais sache que c'est là si tu vois
des nombres absurdes après un transfert.

---

## 7. La contrainte sur les types : Pod

bytemuck ne marche que sur des types « plats » — appelés **Pod** (Plain Old Data) :
`u8`, `u16`, `u32`, `u64`, `i32`, `f32`, `f64`, et les tableaux/structs faits
**uniquement** de ceux-là.

Ça marche donc parfaitement pour ton CSR (des entiers et des flottants). Ça **ne
marche pas** sur un `Vec<String>` (une String contient un pointeur, pas plat) —
pour la table de symboles, tu écriras les chaînes autrement (longueur + octets
UTF-8, ou un `\n` entre chaque).

### Pour une struct à toi

Si tu veux caster une struct maison (ex. un triplet `{source: u32, role: u8,
cible: u32}`), il faut la déclarer Pod :

```rust
use bytemuck::{Pod, Zeroable};

#[repr(C)]                        // disposition mémoire prévisible
#[derive(Clone, Copy, Pod, Zeroable)]
struct Triplet {
    source: u32,
    cible: u32,
    role: u32,     // note : u32 et pas u8, pour éviter le padding (voir piège)
}
```

**Piège du padding :** une struct `{u32, u8}` fait en réalité 8 octets, pas 5 — le
compilateur ajoute du « rembourrage » pour aligner. `#[repr(C)]` rend ça
prévisible, mais pour rester simple, garde des champs de même taille, ou écris les
colonnes séparément (ce que tu fais déjà : debuts, voisins, poids en tableaux
distincts, pas en struct).

---

## 8. Ce qu'il faut retenir

- `cast_slice(&tableau)` : tableau typé ↔ octets, **zéro copie**.
- `bytes_of(&valeur)` : une seule valeur → octets.
- Écris les **tailles** avant les données, pour savoir découper à la relecture.
- Marche sur les types plats (Pod) : tes entiers et flottants. Pas sur `String`.
- Sur une seule machine, ne te soucie pas de l'endianness.

**bytemuck seul suffit pour toute la persistance de l'étape 1.** Passe à rkyv
(cours 01) seulement quand tu voudras relire sans copier et mmap de gros fichiers.

---

## Références

- **docs.rs/bytemuck** — la doc, fonctions `cast_slice`, `bytes_of`, `pod_read_unaligned`
- **The Rustonomicon**, section « Data Layout » — pour comprendre le padding et
  `#[repr(C)]`

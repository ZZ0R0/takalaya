# memmap2 — mapper un fichier en mémoire

> Fait apparaître un fichier disque comme s'il était déjà en mémoire. C'est ce qui
> rend le démarrage d'une grosse base **instantané** : on n'attend pas de « charger
> 20 Go », le système charge les pages à la demande. Cours 3 §4 pour la théorie ;
> ici, l'usage pratique.

---

## 1. L'idée en une phrase

Au lieu de `std::fs::read` qui **copie tout le fichier dans un `Vec<u8>`** (donc
attend, et occupe la RAM), mmap **fait pointer** une zone mémoire vers le fichier.
Tu lis cette zone comme un tableau ; le système d'exploitation va chercher les
octets sur le disque uniquement quand tu les touches.

```
std::fs::read :  [====== 20 Go copiés en RAM, on attend ======] puis on lit
mmap          :  [pointeur vers le fichier] on lit → pages chargées à la demande
```

---

## 2. Installation

```toml
[dependencies]
memmap2 = "0.9"
```

---

## 3. L'usage de base — lecture

```rust
use memmap2::Mmap;

let fichier = std::fs::File::open("base.bin")?;

// map est unsafe : voir le piège §6
let carte = unsafe { Mmap::map(&fichier)? };

// carte se comporte comme un &[u8]
println!("taille : {} octets", carte.len());
let premier_octet = carte[0];

// combiné avec bytemuck : lire le fichier comme un tableau de u32, sans copie
let entiers: &[u32] = bytemuck::cast_slice(&carte);
```

`carte` est un `&[u8]` sur le fichier entier. Avec bytemuck (cours 03) ou rkyv
(cours 01), tu l'interprètes comme tes structures — **sans jamais copier**.

---

## 4. L'exemple takalaya : charger un CSR mappé

```rust
struct CsrMappe {
    _carte: Mmap,          // on garde la carte vivante (voir §5)
    debuts: *const u32,    // pointeurs dans la carte
    // ... en pratique, on expose des tranches, voir plus bas
}

fn ouvrir_csr(chemin: &str) -> std::io::Result<Mmap> {
    let fichier = std::fs::File::open(chemin)?;
    let carte = unsafe { Mmap::map(&fichier)? };
    Ok(carte)
}

// puis, pour lire les voisins du nœud i (le CSR est dans la carte) :
fn voisins<'a>(carte: &'a [u8], debut: usize, fin: usize) -> &'a [u32] {
    let tous: &[u32] = bytemuck::cast_slice(carte);
    &tous[debut..fin]
}
```

Le fichier de 20 Go est « ouvert » en une milliseconde. Lire les voisins d'un nœud
charge seulement la page qui les contient (~4 Ko), pas les 20 Go. **C'est la cible
de l'étape 6.**

---

## 5. La règle de vie : la carte doit survivre aux données

Les tranches que tu tires de la carte (`&[u32]`…) **pointent dedans**. Si la carte
est détruite, ces tranches deviennent invalides. Donc :

> **Garde la `Mmap` vivante aussi longtemps que tu lis dedans.**

En pratique, tu la stockes dans ta struct `Base`, à côté des vues :

```rust
struct Base {
    carte: Mmap,           // possède le mapping
    // les méthodes lisent dans self.carte à la demande
}
```

Rust t'y aide : les *lifetimes* (`<'a>` dans l'exemple §4) expriment « cette
tranche vit tant que la carte vit ». Si tu essaies d'en garder une après la carte,
le compilateur refuse — encore une protection.

---

## 6. Le piège : `unsafe` et la modification externe

`Mmap::map` est marqué **`unsafe`**. Pourquoi ? Parce que Rust ne peut pas garantir
que le fichier ne change pas **pendant** que tu le lis. Si un autre programme
tronque ou modifie le fichier mappé sous tes pieds, tu peux lire des données
corrompues ou planter.

Pour takalaya, en usage normal (tu ouvres un fichier que toi seul écris, tu ne le
modifies pas pendant la lecture), c'est sûr. Le `unsafe` est une formalité qui dit
« je promets que ce fichier est stable pendant que je le lis ». Respecte cette
promesse : ne réécris pas un fichier mappé en cours de lecture.

---

## 7. Lecture seule vs écriture

- **`Mmap`** (ce qu'on a vu) : **lecture seule**. Parfait pour la restitution — le
  graphe figé qu'on interroge.
- **`MmapMut`** : mapping modifiable. Écrire dans la carte écrit dans le fichier.
  Plus délicat (synchronisation, `flush`). **Tu n'en as pas besoin en V1** : tu
  écris le fichier avec `File::write` (cours 03/bytemuck), tu ne le mappes qu'en
  lecture.

Reste sur `Mmap` (lecture) tant que ton modèle est « ré-ingérer pour reconstruire »
plutôt que « muter le fichier en place ».

---

## 8. Le bon combo pour takalaya

```
écriture (ingestion, rare) :  File::create + bytemuck/rkyv  → un fichier
lecture (restitution, chaud):  Mmap::map + bytemuck/rkyv     → zéro-copie, instantané
```

Tu écris rarement (à la construction du graphe), tu lis constamment (le
raisonneur). mmap optimise exactement le bon côté.

---

## 9. Ce qu'il faut retenir

- mmap = le fichier vu comme de la mémoire, chargé par pages à la demande.
- Démarrage **instantané** même sur un fichier plus gros que la RAM.
- Se combine avec bytemuck (tableaux) ou rkyv (structures) pour du zéro-copie.
- **Garde la `Mmap` vivante** tant que tu lis dedans (le compilateur veille).
- `unsafe` = « je promets que le fichier ne change pas pendant la lecture ».
- V1 : `Mmap` lecture seule suffit. Pas de `MmapMut`.

---

## Références

- **docs.rs/memmap2** — l'API, `Mmap::map`, `MmapOptions`
- Cours 3 §4 de ce cursus — la théorie du memory-mapping
- **LMDB** — un moteur de base entièrement fondé sur mmap, si tu veux voir jusqu'où
  ça va

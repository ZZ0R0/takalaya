# rkyv — sérialisation zéro-copie

> La bibliothèque que tu as demandée. Elle sérialise des structures Rust
> **complexes** (pas seulement des tableaux plats) et permet de les relire **sans
> désérialiser** — d'où « zéro-copie ». Lis d'abord le cours bytemuck (03) : si tes
> données sont de simples tableaux, bytemuck suffit et rkyv est superflu. rkyv
> devient utile quand tu sérialises **des structures avec des champs variés**.
>
> **Mise à jour (cadrage, D18) :** contrairement à ce que dit la §2 ci-dessous, rkyv est
> utilisé **dès l'étape 1** — pas bytemuck. Raison : la persistance doit rendre des
> structures **modifiables** (consolidation, étape 8) et la base aura vite des colonnes
> creuses hétérogènes. Les appels exacts sont dans `roadmap/01-noyau.md`, pas 11 —
> dont le piège d'**alignement** (`AlignedVec<16>`) que ce cours ne mentionne pas.

---

## 1. La différence avec bytemuck, en une image

**bytemuck** : tu prends un `Vec<u32>` et tu le vois comme des octets. Marche sur
les types **plats** (Pod). Pour une struct avec un `Vec`, une `String`, une
`HashMap` dedans — il ne sait pas faire.

**rkyv** : tu prends une struct **arbitraire** (avec des `Vec`, des `String`, des
champs imbriqués) et il la sérialise entièrement. Et au rechargement, il te donne
accès aux données **directement dans les octets du fichier**, sans reconstruire les
structures en mémoire.

```
bincode/serde classique :  octets ──[désérialise, alloue tout]──▶ struct   (lent)
rkyv (zéro-copie)       :  octets ──[lit directement dedans]────▶ &struct  (instantané)
```

C'est ce « lire directement dedans » qui fait la vitesse : charger un graphe de
20 Go ne coûte presque rien, car on ne reconstruit rien — on lit sur place.

---

## 2. Quand l'utiliser dans takalaya, honnêtement

| Situation | Outil |
|---|---|
| Écrire les trois tableaux du CSR (u32, f32) | **bytemuck suffit** (cours 03) |
| Écrire la table de symboles (Vec<String>) | rkyv **ou** format manuel |
| Écrire toute la `Base` d'un coup (CSR + symboles + colonnes) | **rkyv brille** |
| Relire un gros fichier sans le charger en RAM | **rkyv + mmap** (cours 02) |

**Recommandation :** commence en bytemuck (étape 1, B6). Passe à rkyv quand ta
`Base` a plusieurs champs de natures différentes et que tu veux tout sérialiser en
une fois — typiquement à l'étape 6 (échelle). Ce cours te prépare à ce moment.

---

## 3. Installation

```toml
[dependencies]
rkyv = "0.8"
```

*(rkyv a beaucoup changé entre 0.7 et 0.8 ; l'API ci-dessous vise 0.8. Vérifie
`docs.rs/rkyv` pour ta version — c'est la bibliothèque la plus susceptible d'avoir
des différences d'API de toutes celles du cursus.)*

---

## 4. Rendre une struct sérialisable

Tu ajoutes trois `derive` :

```rust
use rkyv::{Archive, Serialize, Deserialize};

#[derive(Archive, Serialize, Deserialize)]
struct Symboles {
    noms: Vec<String>,
    // (l'index HashMap se reconstruit au chargement, on ne le sérialise pas)
}
```

- **`Archive`** : génère une version « archivée » de ta struct (`ArchivedSymboles`),
  celle qu'on lit directement dans les octets.
- **`Serialize`** : struct → octets.
- **`Deserialize`** : octets → struct reconstruite (si tu veux la version complète,
  pas zéro-copie).

---

## 5. Sérialiser

```rust
let symboles = Symboles {
    noms: vec!["math".into(), "science".into()],
};

// struct → Vec<u8>
let octets = rkyv::to_bytes::<rkyv::rancor::Error>(&symboles).unwrap();
std::fs::write("symboles.rkyv", &octets).unwrap();
```

`to_bytes` produit un tampon d'octets contenant la structure entière, prête à
mapper.

---

## 6. Relire — les deux modes

### Mode zéro-copie (le rapide, l'intérêt de rkyv)

```rust
let octets = std::fs::read("symboles.rkyv").unwrap();

// accès direct dans les octets, SANS reconstruction
let archive = rkyv::access::<ArchivedSymboles, rkyv::rancor::Error>(&octets).unwrap();

// on lit directement : archive.noms est utilisable
println!("{}", archive.noms[0]);   // "math" — lu dans le fichier, rien alloué
```

`archive` **pointe dans `octets`**. Aucune allocation, aucune copie. C'est ce qui
rend le chargement d'un gros fichier instantané. La contrepartie : `archive` est en
**lecture seule** et vit tant que `octets` vit.

### Mode reconstruction (la struct complète, mutable)

```rust
let symboles: Symboles =
    rkyv::deserialize::<Symboles, rkyv::rancor::Error>(archive).unwrap();
// maintenant tu as une vraie Symboles, possédée et modifiable — mais tu as payé
// la reconstruction (allocation de tous les Vec/String)
```

**La règle :** pour **lire** un graphe figé (restitution), mode zéro-copie —
instantané. Pour **modifier** (ingestion, édition), reconstruis, ou travaille sur
tes structures normales et re-sérialise.

---

## 7. Le mariage avec mmap — le vrai gain

Le zéro-copie prend tout son sens avec mmap (cours 02). Au lieu de
`std::fs::read` (qui charge le fichier en RAM), tu **mappes** le fichier et rkyv
lit dedans :

```rust
let fichier = std::fs::File::open("base.rkyv").unwrap();
let carte = unsafe { memmap2::Mmap::map(&fichier).unwrap() };

// rkyv lit directement dans le fichier mappé — le système charge les pages à la demande
let archive = rkyv::access::<ArchivedBase, rkyv::rancor::Error>(&carte).unwrap();
```

Résultat : une `Base` de 20 Go « ouverte » en millisecondes, dont seules les
parties réellement touchées sont chargées du disque. **C'est la cible de l'étape 6
(« Wikipédia rechargé en secondes »).**

---

## 8. Le piège : les types archivés sont différents

`archive.noms` n'est **pas** un `Vec<String>`, c'est un `ArchivedVec<ArchivedString>`.
Ça se lit comme un `Vec` (indexation, itération, `.len()`), mais ce n'est pas le
même type. Tu ne peux pas le passer là où un `&[String]` est attendu sans
conversion. En pratique :

- pour **lire** (comparer, itérer, afficher) : les types archivés suffisent.
- pour **passer à du code qui veut les vrais types** : soit tu adaptes ce code à
  accepter les types archivés, soit tu reconstruis (§6 mode 2).

C'est le prix du zéro-copie : deux familles de types (normale et archivée).

---

## 9. rkyv ou bytemuck — le verdict pour toi

- **CSR seul (tableaux d'entiers/flottants)** → bytemuck. Plus simple, aucune
  contrainte de types archivés.
- **Base entière hétérogène + gros fichier mappé** → rkyv. Le zéro-copie sur mmap
  est imbattable au chargement.

Tu peux même **mélanger** : écrire le CSR en bytemuck (simple) et la table de
symboles + colonnes en rkyv, dans deux fichiers. Rien ne t'oblige à tout faire avec
une seule bibliothèque.

---

## 10. Ce qu'il faut retenir

- rkyv sérialise des structures **complexes**, là où bytemuck ne fait que le plat.
- Son intérêt : le **zéro-copie** — relire sans reconstruire, instantané sur gros
  fichier, surtout avec mmap.
- Les données relues sont des **types archivés** (`ArchivedX`), lisibles mais
  distincts des types normaux.
- Pour l'étape 1, **bytemuck suffit**. rkyv est pour l'échelle (étape 6).

---

## Références

- **rkyv.org** — le guide officiel (« The rkyv book »)
- **docs.rs/rkyv** — l'API de ta version (vérifie le numéro, l'API bouge)
- Comparaison **serde vs rkyv** — rkyv.org explique quand chacun gagne

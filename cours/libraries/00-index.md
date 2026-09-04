# Les bibliothèques de takalaya — index

> Un cours par bibliothèque, orienté sur **ton usage réel** dans takalaya. Chaque
> cours : à quoi elle sert ici, comment l'installer, les fonctions dont tu as
> besoin avec des exemples, et les pièges.

---

## Ce qu'il te faut, par phase

| Phase | Bibliothèque | Rôle | Cours |
|---|---|---|---|
| **Fondation** | `pyo3` | exposer le Rust à Python | déjà couvert (cours 08) |
| **Fondation** | `maturin` | compiler le paquet mixte | déjà couvert (cours 08) |
| **Persistance** | `rkyv` | sérialisation : le canonique (from_bytes) et le cache archivé mmap (access) — D17/D18 | `01-rkyv.md` |
| **Persistance** | `memmap2` | mapper un fichier en mémoire (démarrage instantané) | `02-memmap2.md` |
| **Bas niveau** | `bytemuck` | réinterpréter des tableaux d'octets sans copie | `03-bytemuck.md` |
| **Confort** | `thiserror` | définir tes types d'erreur proprement | `04-thiserror.md` |
| **Perf (plus tard)** | `rayon` | paralléliser une boucle en une ligne | `05-rayon.md` |
| **Perf (plus tard)** | `roaring` | bitmaps compressés (colonnes de portée creuses) | `06-roaring.md` |
| **Test (plus tard)** | `criterion` | mesurer le temps d'une fonction sérieusement | `07-criterion.md` |

---

## L'ordre où tu en auras besoin

**Pour l'étape 1 (le socle) :**
1. `bytemuck` (cours 03) — dès B4/B6, pour écrire le CSR en octets.
2. `rkyv` (cours 01) **ou** octets bruts + bytemuck — pour B6 (persistance).
3. `memmap2` (cours 02) — pour B6 quand tu veux le démarrage instantané.
4. `thiserror` (cours 04) — dès que tu as plus de deux sortes d'erreurs.

**Deux voies pour la persistance, à choisir :**
- **Simple d'abord** : `bytemuck` seul écrit tes `Vec<u32>`/`Vec<f32>` en octets
  bruts. Suffit largement pour commencer. → cours 03.
- **Plus tard** : `rkyv` quand tu veux relire sans désérialiser (zéro-copie) et
  mmap de gros fichiers. → cours 01.

Ne prends pas rkyv d'emblée si bytemuck suffit. Le cours 01 t'explique **quand** le
passage se justifie.

**Pour plus tard (étapes 3+) :** rayon, roaring, criterion — cours écrits, à lire
le moment venu.

---

## Comment ajouter une dépendance

Dans `Cargo.toml`, section `[dependencies]` :

```toml
[dependencies]
pyo3 = { version = "0.22", features = ["extension-module"] }
bytemuck = "1"
rkyv = "0.8"
memmap2 = "0.9"
thiserror = "1"
```

Ou en ligne de commande : `cargo add bytemuck`.

Les numéros de version évoluent — `cargo add` prend la dernière stable. Les APIs
montrées dans ces cours peuvent varier légèrement entre versions majeures ; la doc
`docs.rs/<nom>` de ta version fait toujours foi.

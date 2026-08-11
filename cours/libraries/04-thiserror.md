# thiserror — définir tes erreurs proprement

> Petit outil, gros confort. Dès que takalaya a plus de deux sortes d'erreurs
> (notion vide, fichier illisible, lien inexistant…), thiserror te fait un type
> d'erreur propre en quelques lignes, qui se convertit tout seul vers Python via
> PyO3.

---

## 1. Le problème

En Rust, une fonction qui peut échouer rend `Result<T, E>` où `E` est ton type
d'erreur (cours 06 §7). Sans outil, définir un type d'erreur qui regroupe plusieurs
cas est verbeux : il faut implémenter `Display`, `Error`, les conversions… à la
main.

thiserror génère tout ça à partir d'une simple énumération.

---

## 2. Installation

```toml
[dependencies]
thiserror = "1"
```

---

## 3. Définir tes erreurs

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ErreurTakalaya {
    #[error("notion vide")]
    NotionVide,

    #[error("le lien {source} → {cible} n'existe pas")]
    LienInexistant { source: String, cible: String },

    #[error("poids invalide : {0}")]     // {0} = le premier champ
    PoidsInvalide(f32),

    // conversion automatique depuis une erreur d'entrée/sortie
    #[error("erreur de fichier : {0}")]
    Fichier(#[from] std::io::Error),
}
```

Chaque variante est un cas d'erreur. Le `#[error("...")]` définit le message
lisible. Les `{champ}` ou `{0}` insèrent les données de l'erreur.

---

## 4. L'utiliser dans tes fonctions

```rust
type Resultat<T> = Result<T, ErreurTakalaya>;   // raccourci pratique

fn accumuler(&mut self, source: &str, poids: f32) -> Resultat<()> {
    if source.is_empty() {
        return Err(ErreurTakalaya::NotionVide);
    }
    if poids < 0.0 {
        return Err(ErreurTakalaya::PoidsInvalide(poids));
    }
    // ... ajout normal ...
    Ok(())
}
```

---

## 5. Le `#[from]` — conversion automatique

La variante `Fichier(#[from] std::io::Error)` est puissante : elle permet à
l'opérateur `?` de **convertir automatiquement** une erreur d'entrée/sortie en ton
type d'erreur.

```rust
fn charger(&mut self, chemin: &str) -> Resultat<()> {
    let octets = std::fs::read(chemin)?;   // std::io::Error → ErreurTakalaya::Fichier
    //                                 ^ le ? convertit tout seul grâce à #[from]
    // ... traiter octets ...
    Ok(())
}
```

Sans `#[from]`, le `?` refuserait (types d'erreur incompatibles). Avec, il convertit
et propage. Tu chaînes ainsi des opérations qui échouent de façons différentes sous
un seul type.

---

## 6. Le pont avec PyO3 — convertir vers une exception Python

Quand ta méthode `#[pymethods]` rend ton `ErreurTakalaya`, PyO3 a besoin de savoir
en quelle exception Python la transformer. Tu ajoutes une conversion :

```rust
use pyo3::exceptions::PyValueError;
use pyo3::PyErr;

impl From<ErreurTakalaya> for PyErr {
    fn from(e: ErreurTakalaya) -> PyErr {
        PyValueError::new_err(e.to_string())   // ton message devient le message Python
    }
}
```

Maintenant, une méthode exposée peut rendre `Result<T, ErreurTakalaya>` et PyO3
lèvera une `ValueError` en Python avec ton message :

```rust
#[pymethods]
impl Base {
    fn accumuler(&mut self, source: &str, poids: f32) -> Result<(), ErreurTakalaya> {
        // ... rend Err(ErreurTakalaya::NotionVide) si besoin
    }
}
```

```python
try:
    base.accumuler("", 1.0)
except ValueError as e:
    print(e)     # "notion vide"
```

C'est exactement le comportement attendu par ton test T1.13.

---

## 7. Quand l'introduire

- **Pas dès B1** : une seule sorte d'erreur, un simple `Option` ou un `Result` avec
  message suffit.
- **Dès B3/B6** : quand tu as plusieurs cas (notion vide, lien inexistant, fichier
  illisible), thiserror évite la répétition et le pont PyO3 devient propre.

Ce n'est pas urgent, mais ça rend le code lisible et les erreurs Python correctes.
Un bon investissement au moment de l'assemblage (B8).

---

## 8. Ce qu'il faut retenir

- Une `enum` décorée `#[derive(Error)]` = ton type d'erreur complet.
- `#[error("...")]` définit le message ; `{champ}`/`{0}` insèrent les données.
- `#[from]` laisse le `?` convertir automatiquement d'autres erreurs.
- Un `impl From<ErreurTakalaya> for PyErr` fait le pont vers les exceptions Python.

---

## Références

- **docs.rs/thiserror** — la doc, très courte, tout est dans les attributs
- **anyhow** — la bibliothèque sœur, pour les erreurs *dans les applications* (pas
  les bibliothèques). Pour takalaya qui est une bibliothèque, thiserror est le bon
  choix ; anyhow serait pour un binaire.

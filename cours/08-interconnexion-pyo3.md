# Cours 8 — L'interconnexion Rust ↔ Python avec PyO3

> Comment ton code Rust devient importable en Python. C'est le pont entre tes deux
> moitiés : toi tu écris le Rust, il s'expose à Python, le wrapper et les tests
> l'utilisent. On construit un exemple complet de bout en bout — un « Compteur » —
> pour que tu voies chaque pièce.

---

## 1. Le principe en une image

```
   ton code Rust          maturin           Python
   (src/lib.rs)      ───compile en───▶   import takalaya
   #[pyclass]         un module natif     t = Takalaya()
   #[pymethods]         (.so / .pyd)      t.ajouter(...)
```

- **PyO3** : la bibliothèque Rust qui décore ton code pour qu'il parle à Python.
- **maturin** : l'outil qui compile ton Rust en un *module Python* installable.

Tu écris du Rust normal, tu ajoutes quelques annotations (`#[pyclass]`…), maturin
en fait un paquet Python. Aucun code de liaison à écrire à la main.

---

## 2. La structure d'un projet mixte

```
takalaya/
├── Cargo.toml              # config Rust (dépendances, type de lib)
├── pyproject.toml          # config maturin (comment builder le paquet Python)
├── src/
│   └── lib.rs              # TON code Rust (les briques + les annotations PyO3)
├── python/
│   └── takalaya/
│       └── __init__.py     # le wrapper Python (habille le module natif)
└── tests/
    ├── lancer.py           # le lanceur de tests
    └── test_etape1.py      # les 21 tests
```

Le module natif compilé s'appellera `takalaya._takalaya` (le `_` par convention =
« interne »). Le wrapper `__init__.py` l'importe et expose une interface propre.

---

## 3. Les deux fichiers de configuration

### Cargo.toml — la config Rust

```toml
[package]
name = "takalaya"
version = "0.1.0"
edition = "2021"

[lib]
name = "_takalaya"          # le nom du module natif
crate-type = ["cdylib"]     # cdylib = bibliothèque chargeable par Python

[dependencies]
pyo3 = { version = "0.22", features = ["extension-module"] }
```

*(La version de PyO3 évolue ; `0.22` est un exemple, vérifie la dernière stable.
Les détails d'API ci-dessous peuvent varier d'une version à l'autre — la doc PyO3
de ta version fait foi.)*

### pyproject.toml — la config maturin

```toml
[build-system]
requires = ["maturin>=1.0"]
build-backend = "maturin"

[project]
name = "takalaya"
requires-python = ">=3.9"

[tool.maturin]
python-source = "python"           # où est le code Python (le wrapper)
module-name = "takalaya._takalaya" # le module natif dans le paquet
```

---

## 4. Exposer du Rust à Python — les quatre annotations

Voici l'exemple complet. Un compteur, dans `src/lib.rs` :

```rust
use pyo3::prelude::*;

// #[pyclass] : cette struct devient une classe Python
#[pyclass]
struct Compteur {
    valeur: u64,
}

// #[pymethods] : ce bloc expose les méthodes à Python
#[pymethods]
impl Compteur {
    // #[new] : le constructeur Python (Compteur() en Python)
    #[new]
    fn new() -> Self {
        Compteur { valeur: 0 }
    }

    // une méthode qui modifie
    fn incrementer(&mut self, n: u64) {
        self.valeur += n;
    }

    // une méthode qui lit et rend une valeur
    fn valeur(&self) -> u64 {
        self.valeur
    }
}

// #[pymodule] : la fonction qui déclare le contenu du module
#[pymodule]
fn _takalaya(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Compteur>()?;   // on enregistre la classe
    Ok(())
}
```

Récapitulatif des quatre :
- **`#[pyclass]`** sur une struct → une classe Python.
- **`#[pymethods]`** sur un bloc `impl` → ses méthodes deviennent appelables.
- **`#[new]`** sur une méthode → le constructeur (`Compteur()`).
- **`#[pymodule]`** sur une fonction (nommée comme le module natif) → déclare ce
  qui est exporté.

---

## 5. Les types qui traversent la frontière

PyO3 convertit automatiquement entre les types Rust et Python. Les correspondances
à connaître :

| Rust | Python | Note |
|---|---|---|
| `u32`, `u64`, `i64` | `int` | |
| `f32`, `f64` | `float` | tes poids |
| `bool` | `bool` | |
| `String`, `&str` | `str` | tes noms de notions |
| `Vec<T>` | `list` | tes listes de liens |
| `(A, B)` | `tuple` | ex. `(cible, poids)` |
| `Option<T>` | la valeur, ou `None` | tes liens qui existent ou pas |
| `Result<T, E>` | la valeur, ou une **exception levée** | tes erreurs |
| `HashMap<K, V>` | `dict` | |

**Exemple concret pour takalaya :**

```rust
// rendre une liste de (nom, poids) → devient une list[tuple[str, float]] en Python
fn liens(&self, notion: &str) -> Vec<(String, f32)> {
    // ... construit le vecteur ...
    vec![("science".to_string(), 2.0), ("calcul".to_string(), 3.0)]
}
```

En Python :
```python
t.liens("math")   # → [("science", 2.0), ("calcul", 3.0)]
```

---

## 6. Rendre l'absence et les erreurs

### Option → valeur ou None

```rust
// le lien existe (Some) ou pas (None) — ton test T1.5
fn poids(&self, source: &str, cible: &str) -> Option<f32> {
    // ... si trouvé : Some(5.0) ; sinon : None
}
```
```python
t.poids("math", "science")   # → 5.0  ou  None
```

### Result → succès ou exception

```rust
use pyo3::exceptions::PyValueError;

fn ajouter(&mut self, source: &str, poids: f32) -> PyResult<()> {
    if source.is_empty() {
        return Err(PyValueError::new_err("notion vide"));  // lève une exception Python
    }
    // ... ajout normal ...
    Ok(())
}
```
```python
try:
    t.ajouter("", 1.0)
except ValueError as e:
    print(e)     # → "notion vide"
```

**`PyResult<T>`** est un raccourci pour `Result<T, PyErr>`. Rends ça quand une
opération peut échouer côté Python (ton test T1.13, notion vide).

---

## 7. Construire et utiliser — le cycle complet

```bash
# 1. installer maturin (une fois, dans ton venv)
pip install maturin

# 2. compiler le Rust et l'installer dans le venv, à chaque changement de Rust
maturin develop

# 3. c'est prêt : Python voit le module
python
>>> from takalaya._takalaya import Compteur
>>> c = Compteur()
>>> c.incrementer(5)
>>> c.valeur()
5
```

`maturin develop` est ta commande de boucle : tu modifies le Rust, tu relances
`maturin develop`, tu retestes. (Il y a aussi `maturin build` pour produire un
paquet distribuable, mais `develop` suffit pour travailler.)

---

## 8. Le wrapper Python — habiller le module natif

Le module natif (`_takalaya`) est brut. Le wrapper `python/takalaya/__init__.py`
lui met une belle interface : valeurs par défaut, docstrings, validations douces.

```python
"""takalaya — base de données mémoire-vectorielle-graphe de Cortex."""

from ._takalaya import Compteur   # importe la classe native

# on peut ré-exposer telle quelle...
__all__ = ["Compteur"]

# ...ou envelopper pour ajouter de l'ergonomie :
class Base:
    """Interface conviviale par-dessus le module natif."""

    def __init__(self):
        self._natif = Compteur()

    def incrementer(self, n=1):        # valeur par défaut, absente du Rust
        self._natif.incrementer(n)

    def valeur(self):
        return self._natif.valeur()
```

Puis, en Python :
```python
from takalaya import Base
b = Base()
b.incrementer()      # n=1 par défaut
```

**C'est là que tu ajoutes le confort Python sans alourdir le Rust.** Le Rust reste
minimal et rapide ; le wrapper rend l'usage agréable.

---

## 9. Le piège à connaître : &mut self et le partage

Python peut avoir plusieurs références au même objet. Rust interdit deux emprunts
mutables simultanés. PyO3 gère ça avec un verrou à l'exécution : si ton code Python
appelle une méthode `&mut self` alors qu'une autre est en cours sur le même objet,
tu obtiens une erreur `RuntimeError: Already borrowed`. En pratique, en usage
mono-thread normal, ça n'arrive pas. À savoir si tu vois ce message.

---

## 10. Ce que ça donne pour ton assemblage (B8)

1. Tu as B1–B7 en Rust pur, testées par `cargo test`.
2. Tu crées une struct `Base` (ou le nom que tu veux) qui les réunit.
3. Tu la décores : `#[pyclass]`, `#[pymethods]`, `#[new]`, et tu l'ajoutes au
   `#[pymodule]`.
4. Chaque opération de l'API (accumuler, poids, liens, proches, écrire…) devient
   une méthode `#[pymethods]`, avec les bons types de retour (`Option`, `Vec`,
   `PyResult`).
5. `maturin develop`, puis les 21 tests Python tournent contre elle.

**L'ordre d'or (rappel du plan) :** tout tester en Rust d'abord (`cargo test`),
n'ajouter les annotations PyO3 qu'à la fin. Un bug trouvé en Rust pur se corrige en
minutes ; le même bug à travers la frontière Python coûte des heures.

---

## 11. Récapitulatif des commandes

| Commande | Quand |
|---|---|
| `cargo test` | valider une brique Rust en isolation |
| `cargo build` | vérifier que ça compile |
| `maturin develop` | compiler + installer dans le venv (après chaque changement Rust) |
| `python tests/lancer.py` | lancer les 21 tests d'assemblage |

---

## Références

- **PyO3 User Guide** (`pyo3.rs`) — la doc de référence, section « Class » et
  « Conversions ». **Vérifie la version**, l'API bouge entre versions majeures.
- **maturin** (`maturin.rs`) — « Tutorial » pour le premier build
- **PyO3 examples** — le dépôt `github.com/PyO3/pyo3`, dossier `examples/`

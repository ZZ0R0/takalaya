# Cours 7 — Syntaxe Python, l'essentiel pour le wrapper et les tests

> Python te sert à deux choses dans takalaya : **envelopper** le module Rust dans
> une interface agréable, et **tester** l'ensemble. Python est plus simple que
> Rust — pas de types obligatoires, pas d'ownership. Voici juste ce qu'il te faut.

---

## 1. Variables et types

```python
x = 5                    # pas de déclaration, pas de type obligatoire
poids = 2.5              # flottant
nom = "math"             # texte (guillemets simples ou doubles, au choix)
vrai = True              # booléen (majuscule !)
rien = None              # l'équivalent de l'absence (le "null" de Python)

# les types existent mais sont optionnels (annotations) :
def f(nom: str, poids: float) -> int:
    ...
```

**Différence clé avec Rust :** tout est mutable, rien n'est déclaré, l'indentation
remplace les accolades.

---

## 2. L'indentation fait la structure

Python n'a **pas** d'accolades. Les blocs sont définis par l'**indentation**
(4 espaces par convention). Le `:` ouvre un bloc.

```python
if poids > 1.0:
    categorie = "fort"       # dans le if (indenté)
    print(categorie)
else:
    categorie = "faible"
# ici on est ressorti du if (désindenté)
```

**Piège n°1 :** mélanger espaces et tabulations casse tout. Configure ton éditeur
en « 4 espaces ».

---

## 3. Fonctions

```python
def additionner(a, b):
    return a + b             # return explicite (contrairement à Rust)

def afficher(nom):
    print(f"notion : {nom}")  # f"..." = f-string, {nom} inséré

# valeur par défaut
def proches(notion, k=10):    # k vaut 10 si non fourni
    ...
```

---

## 4. Les collections

```python
# liste (≈ Vec de Rust) — ordonnée, modifiable
liste = [3, 1, 2]
liste.append(4)               # ajoute à la fin
premier = liste[0]            # 3
tranche = liste[0:2]          # [3, 1]
taille = len(liste)           # 4

# dictionnaire (≈ HashMap) — clé → valeur
d = {"math": 0, "science": 1}
d["calcul"] = 2               # ajouter/modifier
id = d["math"]                # 0
id = d.get("absent", -1)      # -1 si absent (pas d'erreur)
existe = "math" in d          # True

# tuple — comme une liste mais figée (≈ le tuple de Rust)
paire = ("science", 2.0)
nom, poids = paire            # déballage

# ensemble (≈ HashSet)
vus = {1, 2, 3}
vus.add(4)
```

---

## 5. Boucles et compréhensions

```python
# boucle simple
for x in liste:
    print(x)

# avec index
for i, x in enumerate(liste):
    print(i, x)

# deux listes en parallèle (≈ zip de Rust)
for nom, poids in zip(noms, poids_list):
    print(nom, poids)

# COMPRÉHENSION de liste : transformer en une ligne (très pythonique)
doubles = [x * 2 for x in liste]              # [6, 2, 4]
grands = [x for x in liste if x > 1]          # [3, 2] (avec filtre)

# compréhension de dict
table = {nom: i for i, nom in enumerate(noms)}
```

---

## 6. Classes — pour le wrapper

```python
class Takalaya:
    def __init__(self):          # constructeur (appelé à la création)
        self._base = ...          # attribut, préfixe _ = "privé par convention"

    def ajouter(self, source, cible, poids):   # méthode : self en 1er
        self._base.ajouter(source, cible, poids)

    def liens(self, notion):
        return self._base.liens(notion)

# utilisation
t = Takalaya()                   # appelle __init__
t.ajouter("math", "science", 2.0)
```

**`self`** est l'équivalent de `&self`/`&mut self` de Rust, mais toujours explicite
en premier paramètre. **`__init__`** est le `new()`.

---

## 7. Gestion d'erreur et assertions

```python
# try/except : attraper une erreur
try:
    valeur = base.poids("math", "science")
except Exception as e:
    print(f"erreur : {e}")

# lever une erreur
if not nom:
    raise ValueError("notion vide")

# assert : la base de tes tests
assert additionner(2, 3) == 5             # échoue si faux
assert additionner(2, 3) == 5, "message si échec"
```

---

## 8. Imports et modules

```python
import math                     # module entier : math.sqrt(4)
from math import sqrt           # une fonction : sqrt(4)
from takalaya import Takalaya   # ta classe depuis ton package

import time                     # utile pour mesurer (tests de perf)
debut = time.time()
# ... code ...
duree = time.time() - debut
```

---

## 9. Un test complet, de bout en bout

Voici la forme de tes tests d'assemblage (B8). Sans framework, juste des fonctions
et des assertions :

```python
from takalaya import Takalaya

def test_accumuler():
    t = Takalaya()
    t.ajouter("math", "science", 2.0)
    t.ajouter("math", "science", 3.0)
    assert t.poids("math", "science") == 5.0, "l'accumulation doit sommer"

def test_editer_change_la_sortie():
    t = Takalaya()
    t.ajouter("math", "science", 5.0)
    t.modifier("math", "science", 0.0)
    assert t.poids("math", "science") == 0.0, "l'édition doit remplacer"

def test_proximite():
    t = Takalaya()
    t.ajouter("math", "science", 2.0)
    t.ajouter("math", "calcul", 3.0)
    t.ajouter("physique", "science", 4.0)
    t.ajouter("physique", "calcul", 1.0)
    proches = dict(t.proches("math", k=5))
    assert "physique" in proches
    assert proches["physique"] == 11.0     # 2*4 + 3*1

# un lanceur simple
def lancer():
    tests = [test_accumuler, test_editer_change_la_sortie, test_proximite]
    reussis = 0
    for test in tests:
        try:
            test()
            print(f"  ok   {test.__name__}")
            reussis += 1
        except AssertionError as e:
            print(f"  ÉCHEC {test.__name__} : {e}")
        except Exception as e:
            print(f"  ERREUR {test.__name__} : {e}")
    print(f"\n{reussis}/{len(tests)} tests passés")
    if reussis == len(tests):
        print("étape validée")

if __name__ == "__main__":   # exécuté seulement si on lance ce fichier
    lancer()
```

Lancer : `python tests/lancer.py`. C'est le « programme qui teste tout et dit si
c'est OK à 100 % » que tu voulais. **Tu écris les 21 tests des SPECS-TESTS sur ce
modèle.**

---

## 10. Ce qu'il te faut retenir

- Indentation, pas d'accolades. `:` ouvre un bloc.
- `def` pour les fonctions, `class` + `__init__` + `self` pour les objets.
- `[]` liste, `{}` dict, `()` tuple.
- `assert` = ta brique de test.
- `f"{variable}"` pour insérer dans du texte.
- `if __name__ == "__main__":` = le point d'entrée d'un script.

Le cours 8 relie les deux mondes : comment ta classe Python `Takalaya` appelle ton
code Rust.

---

## Références

- **Le tutoriel officiel Python** (`docs.python.org/3/tutorial`) — chapitres 3
  (bases), 4 (contrôle), 5 (collections), 9 (classes)
- **pytest** — si tu veux un vrai framework de test plus tard (`pytest tests/`) ;
  pour commencer, le lanceur maison du §9 suffit

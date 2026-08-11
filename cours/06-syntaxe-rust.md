# Cours 6 — Syntaxe Rust, l'essentiel pour takalaya

> Aide-mémoire pratique. Chaque construction avec un exemple minimal commenté.
> Ordre : d'abord ce qui ressemble aux autres langages, puis les spécificités de
> Rust (ownership, Option/Result, itérateurs), puis structs et tests.
>
> Tout est illustré sur un fil rouge neutre (compteur, annuaire) — pas sur les
> briques de takalaya, que tu écris toi-même.

---

## 1. Variables et mutabilité

```rust
let x = 5;              // immuable par défaut : x ne peut plus changer
let mut y = 5;          // mut = mutable : y peut changer
y = 10;                 // OK
// x = 6;               // ERREUR de compilation : x est immuable

let poids: f32 = 2.5;   // type explicite après ':'
let id = 42u32;         // suffixe de type : 42 en u32
```

**Règle mentale :** en Rust, *rien n'est modifiable sauf si tu écris `mut`*.
C'est l'inverse de Python. Le compilateur t'y oblige.

---

## 2. Les types de base

```rust
// entiers : u = non signé (positif), i = signé. Le nombre = les bits.
let a: u32 = 300_000;      // 0 à ~4 milliards. Pour tes ids de notions.
let b: u64 = 9_000_000;    // très grand. Pour tes clés de triplets.
let c: i32 = -5;           // signé.
let d: u8 = 255;           // 0 à 255. Un octet. Pour tes rôles.

let f: f32 = 2.5;          // flottant 32 bits. Tes poids.
let g: f64 = 2.5;          // flottant 64 bits, plus précis.

let vrai: bool = true;

// Deux types de texte, distinction cruciale :
let emprunte: &str = "math";        // référence vers du texte (léger, immuable)
let possede: String = String::from("math");  // texte alloué, possédé, modifiable
```

**`&str` vs `String` :** `&str` est une *vue* sur du texte existant (tu l'empruntes).
`String` est du texte que tu *possèdes* et peux modifier. Dans une fonction, prends
`&str` en paramètre (souple), rends `String` si tu crées du nouveau texte.

---

## 3. Fonctions

```rust
fn additionner(a: u32, b: u32) -> u32 {
    a + b          // PAS de 'return', PAS de ';' : la dernière expression est le retour
}

fn afficher(nom: &str) {          // pas de '-> ' = ne rend rien
    println!("notion : {}", nom); // {} = emplacement, comme f-string Python
}

// return explicite possible, utile pour sortir tôt :
fn poids_ou_zero(p: f32) -> f32 {
    if p < 0.0 {
        return 0.0;    // sortie anticipée, avec ';'
    }
    p                  // retour normal, sans ';'
}
```

**Le piège n°1 du débutant :** `a + b` sans `;` = « rends `a + b` ». `a + b;` avec
`;` = « calcule et jette ». Le `;` transforme une expression en instruction.

---

## 4. Contrôle du flux

```rust
// if est une EXPRESSION : il rend une valeur
let categorie = if poids > 1.0 { "fort" } else { "faible" };

// match : le switch de Rust, mais exhaustif (tous les cas obligatoires)
match role {
    0 => "agent",
    1 => "patient",
    _ => "autre",       // _ = tous les autres cas
}

// boucle for sur une plage
for i in 0..5 {          // 0,1,2,3,4  (0..=5 inclut 5)
    println!("{}", i);
}

// boucle for sur une collection
for voisin in &liste {   // &liste : on emprunte, on ne consomme pas
    println!("{}", voisin);
}

while condition { /* ... */ }
loop { break; }          // boucle infinie, sortie par break
```

---

## 5. Les collections — le cœur de takalaya

### Vec — un tableau extensible

```rust
let mut v: Vec<u32> = Vec::new();   // vide
v.push(10);                         // ajoute à la fin
v.push(20);
let premier = v[0];                 // accès par index → 10
let taille = v.len();               // → 2
let tranche = &v[0..1];             // une vue sur une partie : [10]

let v2 = vec![1, 2, 3];             // macro de création directe
```

**Tes `debuts`, `voisins`, `poids` du CSR sont des `Vec`.**

### HashMap — table clé → valeur

```rust
use std::collections::HashMap;

let mut table: HashMap<String, u32> = HashMap::new();
table.insert("math".to_string(), 0);      // clé → valeur
table.insert("science".to_string(), 1);

// lire : .get rend une Option (peut être absent)
match table.get("math") {
    Some(&id) => println!("id = {}", id),  // trouvé
    None => println!("absent"),            // pas trouvé
}

// motif fréquent : insérer si absent, sinon récupérer
let id = *table.entry("calcul".to_string()).or_insert(2);
```

**Ta table de symboles est un `HashMap<String, u32>` + un `Vec<String>`.**

### HashSet — ensemble sans doublon

```rust
use std::collections::HashSet;
let mut vus: HashSet<u32> = HashSet::new();
let nouveau = vus.insert(5);   // rend true si ajouté, false si déjà présent
```

**Pratique pour « déjà visité ? » dans les parcours (cours 4).**

---

## 6. Ownership et borrow — LA spécificité de Rust

Le point qui déroute, mais qui protège. Trois règles :

```rust
// 1. Chaque valeur a UN propriétaire.
let a = String::from("math");
let b = a;              // a est MOVED vers b. a n'existe plus.
// println!("{}", a);   // ERREUR : a a été déplacé

// 2. On peut EMPRUNTER au lieu de déplacer, avec &
let a = String::from("math");
let b = &a;             // b emprunte a (référence). a existe toujours.
println!("{} {}", a, b); // OK, les deux marchent

// 3. Emprunt mutable &mut : un seul à la fois
let mut v = vec![1, 2];
let r = &mut v;         // emprunt mutable
r.push(3);              // on peut modifier à travers r
```

**En pratique, dans tes méthodes :**
- `&self` = « je lis l'objet » (lecture, plusieurs à la fois permis)
- `&mut self` = « je modifie l'objet » (écriture, exclusif)
- `self` = « je consomme l'objet » (rare)

Si le compilateur râle sur un « borrow », c'est presque toujours : tu essaies de
modifier une chose que tu es en train de lire ailleurs. Solution habituelle :
sépare la lecture de l'écriture, ou clone la petite donnée nécessaire.

---

## 7. Option et Result — l'absence et l'erreur

Rust n'a **pas** de `null`. À la place, deux types.

```rust
// Option<T> : soit une valeur, soit rien
fn chercher(&self, nom: &str) -> Option<u32> {
    if trouve { Some(42) } else { None }
}

// utilisation
match self.chercher("math") {
    Some(id) => println!("trouvé : {}", id),
    None => println!("absent"),
}

// raccourci si on veut une valeur par défaut
let id = self.chercher("math").unwrap_or(0);  // 0 si None
```

```rust
// Result<T, E> : soit un succès, soit une erreur
fn lire_fichier(chemin: &str) -> Result<String, std::io::Error> {
    std::fs::read_to_string(chemin)   // rend Ok(contenu) ou Err(erreur)
}

// l'opérateur ? : « si erreur, sors et propage »
fn charger(chemin: &str) -> Result<String, std::io::Error> {
    let contenu = lire_fichier(chemin)?;  // ? = déballe, ou retourne l'erreur
    Ok(contenu.to_uppercase())
}
```

**Pour takalaya :** `poids(source, cible)` rend `Option<f32>` (le lien existe ou
pas — c'est ton test T1.5). `ecrire(chemin)` rend `Result<(), Erreur>` (ça marche
ou ça échoue).

---

## 8. Itérateurs — le style Rust pour transformer des données

Très utilisé, très rapide (compilé en boucle optimale). À l'aise avec ça, tu écris
la moitié de takalaya en une ligne.

```rust
let v = vec![3, 1, 2];

// .iter() : parcourir. .map() : transformer. .collect() : rassembler.
let doubles: Vec<u32> = v.iter().map(|x| x * 2).collect();   // [6, 2, 4]
//                              |x| x*2  = fonction anonyme (closure)

// .filter() : garder certains
let grands: Vec<&u32> = v.iter().filter(|&&x| x > 1).collect(); // [3, 2]

// .enumerate() : (index, valeur)
for (i, val) in v.iter().enumerate() {
    println!("v[{}] = {}", i, val);
}

// .zip() : parcourir deux collections en parallèle
for (voisin, poids) in cibles.iter().zip(poids.iter()) {
    println!("{} : {}", voisin, poids);
}

// .sum(), .max(), .min()
let total: u32 = v.iter().sum();

// trier (sur un Vec mutable)
let mut v = vec![3, 1, 2];
v.sort();                                  // [1, 2, 3]
v.sort_by(|a, b| b.cmp(a));                // décroissant : [3, 2, 1]
v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());  // trier des (id, poids) par poids décr.
```

**Le tri par poids décroissant de ton CSR (B4) est un `sort_by`.**

---

## 9. Structs et méthodes — la base de takalaya

```rust
// définir une structure de données
struct Annuaire {
    noms: Vec<String>,
    index: HashMap<String, u32>,
}

// lui attacher des méthodes avec 'impl'
impl Annuaire {
    // constructeur (convention : 'new')
    fn new() -> Self {
        Annuaire {
            noms: Vec::new(),
            index: HashMap::new(),
        }
    }

    // méthode qui MODIFIE : &mut self
    fn ajouter(&mut self, nom: &str) -> u32 {
        if let Some(&id) = self.index.get(nom) {
            return id;                          // déjà présent
        }
        let id = self.noms.len() as u32;        // 'as u32' = conversion de type
        self.noms.push(nom.to_string());
        self.index.insert(nom.to_string(), id);
        id
    }

    // méthode qui LIT : &self
    fn nom(&self, id: u32) -> Option<&str> {
        self.noms.get(id as usize).map(|s| s.as_str())
    }
}

// utilisation
let mut a = Annuaire::new();
let id = a.ajouter("math");        // 0
let meme = a.ajouter("math");      // 0 (déjà là)
```

Cet exemple **est** le squelette d'une table de symboles — mais à toi de
l'adapter, le tester, le compléter pour B1.

---

## 10. Tests unitaires — valider chaque brique

Directement dans le fichier, en bas :

```rust
#[cfg(test)]                    // compilé seulement en mode test
mod tests {
    use super::*;              // importe le code du fichier

    #[test]
    fn ajouter_rend_meme_id() {
        let mut a = Annuaire::new();
        let id1 = a.ajouter("math");
        let id2 = a.ajouter("math");
        assert_eq!(id1, id2);           // échoue si différents
        assert_eq!(id1, 0);
    }

    #[test]
    fn deux_noms_ids_differents() {
        let mut a = Annuaire::new();
        assert_ne!(a.ajouter("math"), a.ajouter("science"));  // ne_ = non égal
    }
}
```

Lancer : `cargo test`. Il compile et exécute tous les `#[test]`, affiche
`ok`/`FAILED` par test. **C'est ton outil de validation brique par brique.**

Assertions utiles : `assert_eq!(a, b)`, `assert_ne!(a, b)`, `assert!(condition)`.

---

## 11. Les erreurs de compilation, comment les lire

Rust refuse de compiler du code douteux. Ses messages sont **précis et
pédagogiques** — lis-les, ils disent quoi faire. Les trois plus fréquents au
début :

- **« cannot borrow as mutable »** → tu modifies une chose déjà empruntée. Sépare
  lecture et écriture, ou finis la lecture avant.
- **« value borrowed after move »** → tu utilises une valeur déplacée. Emprunte
  avec `&` au lieu de déplacer, ou `.clone()` la donnée.
- **« mismatched types »** → un `u32` là où on attend un `usize`, etc. Convertis
  avec `as` (`id as usize`).

**Le compilateur est ton relecteur le plus sévère.** Quand il passe, ton code est
déjà solide sur la mémoire.

---

## 12. Ce qu'il te faut pour B1 à B7

| Brique | Constructions de ce cours |
|---|---|
| B1 symboles | §5 (HashMap, Vec), §9 (struct, impl) |
| B2 adjacence | §5 (Vec de Vec), §9 |
| B3 édition | §7 (Option), §4 (match), §10 (tests) |
| B4 CSR | §5 (Vec), §8 (sort_by, zip) |
| B5 proximité | §5 (HashMap pour scores), §8 (itérateurs) |
| B6 persistance | §7 (Result, ?), les octets bruts (cours 3) |
| B7 texte | §8 (map, collect), formatage `{}` |

Tu as tout. Le cours 8 (PyO3) montrera comment exposer ta struct à Python.

---

## Références

- **The Rust Programming Language** (le livre officiel, gratuit,
  `doc.rust-lang.org/book`) — chapitres 3 (bases), 4 (ownership), 5 (structs),
  6 (enums/match), 8 (collections), 10 (traits), 11 (tests)
- **Rust by Example** (`doc.rust-lang.org/rust-by-example`) — exemples courts
- `cargo test`, `cargo build`, `cargo run` — tes trois commandes de base

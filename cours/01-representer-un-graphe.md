# Cours 1 — Représenter un graphe en mémoire

> Comment poser des nœuds et des arêtes en mémoire, efficacement, et pourquoi
> Rust t'oblige à le faire d'une façon particulière. C'est la fondation : tout le
> reste s'empile dessus.

---

## 1. Le réflexe naïf, et pourquoi Rust le refuse

En pensant « graphe », on imagine des objets qui se pointent les uns les autres :

```rust
struct Noeud {
    nom: String,
    voisins: Vec<&Noeud>,   // ← chaque nœud pointe vers ses voisins
}
```

**Ce code ne compile pas en Rust**, et c'est une bonne nouvelle déguisée.

Rust impose qu'à tout instant, une donnée ait **soit un seul propriétaire qui
peut la modifier, soit plusieurs lecteurs qui ne la modifient pas** — jamais les
deux. C'est le *borrow checker*. Or un graphe est plein de cycles : A pointe B
qui pointe A. Qui possède qui ? Le compilateur ne peut pas le garantir, il
refuse.

Les langages à ramasse-miettes (Python, Java) s'en moquent : ils laissent les
pointeurs se croiser et nettoient plus tard. Rust n'a pas de ramasse-miettes,
donc il t'oblige à une représentation plus saine — qui se trouve être **aussi la
plus rapide**. Le langage te pousse vers le bon design.

---

## 2. La solution : les index à la place des pointeurs

L'idée centrale, universelle dans les graphes performants **quel que soit le
langage** :

> **On ne stocke pas des pointeurs vers des nœuds. On stocke les nœuds dans un
> tableau, et on les désigne par leur position (un entier).**

```rust
struct Graphe {
    noms: Vec<String>,           // noms[i] = le nom du nœud i
    aretes: Vec<Vec<u32>>,       // aretes[i] = les nœuds voisins de i, par index
}
```

Le nœud 5 pointe vers le nœud 12 non pas par une adresse mémoire, mais par le
nombre `12`. Avantages :
- le compilateur est content : il n'y a que des entiers, pas de pointeurs croisés ;
- c'est **compact** : un `u32` fait 4 octets, un pointeur 8 ;
- c'est **rapide** : les entiers voisins sont côte à côte en mémoire, le
  processeur les lit en rafale (on y revient § 5) ;
- c'est **sérialisable** : un tableau d'entiers s'écrit tel quel sur le disque, un
  pointeur non (son adresse ne veut plus rien dire au rechargement).

**C'est ainsi que fonctionne petgraph**, la bibliothèque de graphes de référence
en Rust : ses `NodeIndex` et `EdgeIndex` sont des entiers, pas des pointeurs. Lis
son type `Graph` — tu verras deux `Vec`, un pour les nœuds, un pour les arêtes.

---

## 3. Les trois façons de ranger les arêtes

Selon ce que tu fais, trois structures. Il faut les connaître toutes les trois.

### 3.1 — Liste d'adjacence (souple, pour l'ingestion)

Chaque nœud a sa liste de voisins, qui peut grandir.

```rust
aretes: Vec<Vec<(u32, f32)>>   // aretes[i] = [(voisin, poids), ...]
```

- ✅ On **ajoute** un voisin facilement : `aretes[i].push((j, poids))`.
- ❌ Éparpillé en mémoire : chaque `Vec` est ailleurs, la lecture saute partout.

**C'est la forme d'ingestion.** Tant qu'on construit et qu'on modifie, on veut
cette souplesse.

### 3.2 — CSR, matrice creuse compressée (figée, pour la lecture)

> **CSR** = Compressed Sparse Row. Le format des matrices creuses en calcul
> scientifique, et **exactement ce que ton code Cortex utilise déjà** (`debuts`,
> `cibles`, `poids`).

Au lieu d'un `Vec` par nœud, **trois grands tableaux plats** :

```rust
struct GrapheCSR {
    debuts: Vec<u64>,      // debuts[i]..debuts[i+1] = plage des arêtes du nœud i
    cibles: Vec<u32>,      // toutes les cibles, bout à bout
    poids:  Vec<f32>,      // les poids correspondants
}
```

Pour lire les voisins du nœud `i` :

```rust
let a = debuts[i] as usize;
let b = debuts[i + 1] as usize;
let voisins = &cibles[a..b];    // une tranche contiguë, zéro saut mémoire
```

- ✅ **Ultra-compact et ultra-rapide en lecture** : tout est contigu.
- ❌ **Figé** : ajouter une arête au milieu décale tout. On ne modifie pas un CSR,
  on le **reconstruit**.

**La stratégie gagnante :** ingérer en liste d'adjacence (3.1), puis **compacter**
en CSR pour la lecture. C'est la séparation ingestion/restitution du cours 0, au
niveau de la structure.

### 3.3 — Table de hachage d'arêtes (pour tester l'existence)

Quand on demande souvent « l'arête (i → j) existe-t-elle, et quel poids ? » :

```rust
aretes: HashMap<(u32, u32), f32>
```

- ✅ Test d'existence en temps constant.
- ❌ Pas d'ordre, pas de compacité, coûteux en mémoire par arête.

Utile pendant l'ingestion pour **dédupliquer** (fusionner deux fois la même
arête), moins pour le stockage final.

---

## 4. Le nom des nœuds : la table de symboles

Un graphe manipule des entiers, mais l'humain lit des mots. Il faut traduire dans
les deux sens : `"guitar"` ↔ `4271`. C'est une **table de symboles** (symbol
table / interner), présente dans tout moteur de recherche.

```rust
struct Symboles {
    vers_id: HashMap<String, u32>,   // "guitar" -> 4271
    vers_nom: Vec<String>,           // vers_nom[4271] = "guitar"
}

impl Symboles {
    fn intern(&mut self, nom: &str) -> u32 {
        if let Some(&id) = self.vers_id.get(nom) {
            return id;                        // déjà connu
        }
        let id = self.vers_nom.len() as u32;
        self.vers_id.insert(nom.to_string(), id);
        self.vers_nom.push(nom.to_string());
        id
    }
}
```

**Point de performance :** dans le graphe, ne stocke **jamais** les noms, seulement
les `u32`. Les noms vivent uniquement dans la table de symboles. Un lien `math →
science` est stocké `(3, 17)`, pas `("math", "science")`. Sur des millions
d'arêtes, la différence est énorme (4 octets contre ~16 + allocation).

C'est aussi ce qui rend ton graphe **lisible** : `vers_nom` est la seule chose à
consulter pour rendre le graphe en clair.

---

## 5. Pourquoi la contiguïté décide de la vitesse

Un point que tout le reste suppose, à comprendre une fois pour toutes.

Le processeur ne lit pas la mémoire octet par octet : il la lit par **lignes de
cache** (~64 octets d'un coup). Si les données dont tu as besoin sont côte à côte,
une seule lecture les amène toutes. Si elles sont éparpillées, chaque accès est
une lecture séparée, 100× plus lente (un défaut de cache).

- CSR (§ 3.2) : les voisins d'un nœud sont contigus → une rafale, rapide.
- Liste d'adjacence (§ 3.1) : chaque `Vec` est alloué ailleurs → saut à chaque
  nœud, lent au parcours.

C'est **la** raison de compacter en CSR pour la restitution. Ce n'est pas un détail
d'optimisation, c'est un facteur 10 à 100 sur les parcours, que le raisonneur fera
des millions de fois.

---

## 6. Ce que ça donne pour takalaya

Ta structure a une particularité : **le lien est typé (un rôle) et le nœud peut
être une notion ou une assertion**. Le CSR de base s'étend :

```rust
struct Takalaya {
    symboles: Symboles,
    // CSR étendu : chaque arête porte une cible, un rôle, un poids
    debuts: Vec<u64>,
    cibles: Vec<u32>,
    roles:  Vec<u8>,      // 26 rôles + variantes tiennent sur un octet
    poids:  Vec<f32>,
    // annotations de portée (négation, temps…) : à décider en D2
}
```

C'est presque ton `comptage.py` actuel, transposé en Rust — ce qui confirme que
la fondation est déjà la bonne. Les cours suivants ajoutent : l'index inversé pour
la recherche (cours 2), la persistance (cours 3), le parcours (cours 4), et la
réification qui fait qu'un `u32` de cible peut désigner une assertion (cours 5).

---

## 7. Exercice de compréhension

Avant de passer au cours 2, sache répondre à :

1. Pourquoi stocker `(3, 17)` plutôt que `("math", "science")` ?
2. Quelle structure pour ingérer, quelle structure pour lire, et pourquoi pas la
   même ?
3. Dans un CSR, comment lis-tu les voisins du nœud `i` en une ligne ?
4. Pourquoi un `Vec<Vec<...>>` est-il lent au parcours alors qu'il paraît naturel ?

Si les quatre sont clairs, la fondation tient.

---

## Références

- **petgraph** — `github.com/petgraph/petgraph`, lire `graph_impl.rs`
- **Format CSR** — Wikipédia « Sparse matrix », section Compressed Sparse Row
- Kleppmann, *Designing Data-Intensive Applications*, ch. 3
- Le *borrow checker* — *The Rust Programming Language* (le livre officiel,
  gratuit), ch. 4 « Understanding Ownership »

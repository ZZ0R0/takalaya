# Cours 4 — Parcours et restitution

> La phase que tu anticipes : une fois le graphe construit, comment on l'interroge
> et on s'y déplace. C'est ce que le raisonneur de Cortex consommera. Les
> algorithmes ici imposent des contraintes sur l'ingestion — d'où l'intérêt de les
> connaître tôt.

---

## 1. Les trois façons de sortir de l'information

| Mode | Question | Analogie humaine |
|---|---|---|
| **Consultation** | « quels sont les liens de X ? » | ouvrir une fiche |
| **Recherche** | « qu'est-ce qui ressemble à X ? » | chercher par le sens |
| **Parcours** | « comment aller de X vers la région Y ? » | suivre un raisonnement |

La consultation est triviale (cours 1-2). La recherche est l'intersection de
posting lists (cours 2 § 5). Ce cours traite le **parcours** — le mode propre au
raisonnement, le moins couvert par les bases existantes.

---

## 2. Les deux parcours de base : BFS et DFS

À connaître, ce sont les briques de tout le reste.

- **BFS** (parcours en largeur) : on explore d'abord tous les voisins directs,
  puis leurs voisins, en cercles concentriques. File d'attente (FIFO).
- **DFS** (parcours en profondeur) : on suit une branche jusqu'au bout avant de
  revenir. Pile (LIFO).

```rust
// BFS depuis un nœud de départ
fn bfs(g: &Graphe, depart: u32) {
    let mut vus = HashSet::new();
    let mut file = VecDeque::from([depart]);
    vus.insert(depart);
    while let Some(n) = file.pop_front() {
        for &voisin in g.voisins(n) {
            if vus.insert(voisin) {          // insert rend false si déjà vu
                file.push_back(voisin);
            }
        }
    }
}
```

Ton **régime de chaîne** (marche pas à pas) est un DFS guidé. Ton **régime de
diffusion** (activation qui se propage) est un BFS pondéré. Les deux régimes de la
spec sont ces deux parcours, enrichis.

---

## 3. La diffusion d'activation (spreading activation)

C'est ton régime de diffusion (spec 3.5.4.1), et c'est un algorithme ancien et
établi (Collins & Loftus, 1975). Le principe :

1. On **active** les nœuds de départ à une valeur (1.0).
2. Chaque nœud actif **envoie** une fraction de son activation à ses voisins,
   proportionnelle au poids des liens.
3. L'activation **s'atténue** en se propageant (sinon tout s'allume).
4. Après quelques tours, on lit **ce qui est resté allumé** au-dessus d'un seuil.

```rust
fn diffuser(g: &Graphe, depart: &[u32], tours: usize, atten: f32) -> HashMap<u32,f32> {
    let mut actif: HashMap<u32,f32> = depart.iter().map(|&n| (n, 1.0)).collect();
    for _ in 0..tours {
        let mut apport: HashMap<u32,f32> = HashMap::new();
        for (&n, &charge) in &actif {
            let (voisins, poids) = g.liens(n);
            let total: f32 = poids.iter().sum::<f32>().max(1.0);
            for (&v, &p) in voisins.iter().zip(poids) {
                *apport.entry(v).or_default() += charge * (p / total) * atten;
            }
        }
        for (v, gagne) in apport {
            *actif.entry(v).or_default() += gagne;
        }
    }
    actif
}
```

C'est presque ton `diffuser()` Python de Cortex, transposé. La version rapide
utilise le CSR (voisins contigus) au lieu de HashMap. **C'est là que la contiguïté
du cours 1 paie** : la diffusion touche des millions de nœuds, chaque défaut de
cache se multiplie.

### Le lien mathématique à connaître : PageRank personnalisé

La diffusion d'activation, formalisée, **est** le *Personalized PageRank* —
l'algorithme de Google, restreint à un point de départ. Le connaître te donne :
- une base théorique solide (convergence, stationnarité) ;
- des implémentations de référence rapides ;
- le vocabulaire pour chercher de la littérature.

---

## 4. La marche dirigée : chercher un chemin vers une cible

Ton régime dirigé (spec 3.5.4.2) : on ne diffuse pas au hasard, on va **vers une
région cible**. C'est une recherche de chemin guidée par une heuristique.

L'algorithme de référence : **recherche en faisceau** (*beam search*). À chaque
pas, on garde les `k` meilleurs candidats au lieu du seul meilleur (glouton) ou de
tous (exhaustif).

```
marche dirigée de `depart` vers la région `cible` :
  faisceau = [chemin ne contenant que depart]
  répéter jusqu'à atteindre la cible ou épuiser :
      nouveaux = pour chaque chemin du faisceau,
                     l'étendre par chacun de ses voisins
      scorer chaque nouveau chemin par sa proximité à `cible`
      faisceau = les k meilleurs nouveaux
```

La « proximité à la cible » réutilise l'intersection de posting lists du cours 2.
Le beam search est partout : traduction automatique, reconnaissance vocale,
planification. À connaître de nom et de principe.

---

## 5. La contrainte que la restitution impose à l'ingestion

C'est le point important du cours, celui qui justifie de le lire maintenant.

**Pour parcourir dans les deux sens, il faut les arêtes dans les deux sens.**

La diffusion et la marche remontent parfois les liens à l'envers : « qui pointe
vers `science` ? » autant que « vers qui pointe `math` ? ». Or ton index CSR de
base ne stocke qu'un sens (les liens *sortants*).

Deux réponses, à décider **à l'ingestion** :
- **stocker les deux sens** — un second CSR pour les liens entrants. Double le
  stockage des arêtes, mais rend tout parcours symétrique immédiat.
- **stocker un sens, calculer l'autre** — impossible en lecture rapide sans
  réindexer. À éviter pour le chaud.

C'est la même leçon qu'au cours 2 § 6 : **la forme de la restitution se décide
pendant l'ingestion.** Ajouter le sens inverse après coup = tout réindexer.

---

## 6. L'ordre du parcours — ta question ouverte

Tu avais laissé ouvert (spec 3.5.9) : les arêtes disent *qui est relié à qui*,
pas *dans quel ordre lire*. « manger » puis « dormir » — l'arête `sequence` existe,
mais qu'est-ce qui dit qu'on lit `manger` d'abord ?

Deux écoles, à trancher :
- **l'ordre est dans l'arête** — le rôle `sequence` est orienté, `A → sequence → B`
  signifie A avant B. L'ordre se lit sur le lien.
- **l'ordre est reconstruit au parcours** — le raisonneur, en marchant, produit
  un ordre selon sa politique. L'arête ne le porte pas.

La première est plus simple et suffit sans doute pour la restitution. Elle a une
conséquence d'ingestion : les rôles temporels/logiques (`sequence`, `cause`,
`condition`) doivent être **orientés** et l'orientation fixée à l'extraction. Tu
le fais déjà à moitié — l'arête a une source et une cible.

---

## 7. Ce qu'il faut retenir

- Consultation et recherche sont faciles ; le **parcours** est le mode du
  raisonnement.
- Diffusion = BFS pondéré = PageRank personnalisé. Marche dirigée = beam search.
- Les deux exploitent la contiguïté du CSR — la vitesse du cours 1 sert ici.
- **La restitution impose ses contraintes à l'ingestion** : indexer les deux sens,
  orienter les rôles temporels. À prévoir maintenant, pas après.

---

## 8. Exercice de compréhension

1. En quoi tes deux régimes (diffusion, dirigé) sont-ils BFS et DFS enrichis ?
2. Pourquoi la diffusion d'activation est-elle du PageRank personnalisé ?
3. Qu'est-ce qu'un beam search garde que le glouton jette et que l'exhaustif ne
   peut pas se permettre ?
4. Quelle décision d'ingestion la marche « à l'envers » impose-t-elle ?

---

## Références

- **BFS/DFS, beam search** — Cormen et al., *Introduction to Algorithms*, ou tout
  cours d'algorithmique
- **Spreading activation** — Collins & Loftus, 1975 (déjà dans tes specs)
- **Personalized PageRank** — Page & Brin 1999 pour PageRank ; la variante
  personnalisée est un classique de l'analyse de graphes
- **petgraph** fournit BFS, DFS, Dijkstra en Rust — lire pour l'idiome

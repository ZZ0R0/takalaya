# Mise à jour D58 — les familles appartiennent à la base : ce qui a été fait dans ton code, et où reprendre

> Décision : `SPECS-A-CADRER.md` D58 (17 octobre 2026). Le détail : roadmap 02, pas 2.1 (`reserved.rs`), 2.4 (`Families`, `Layout`,
> le nouveau `new`), 3.1 (`with_nodes`), 3.4.5 (`families` et les lectures) ; roadmaps 03 à 10 ; `REALISATION-FINALE.md` §1.2 ;
> `MODELE.md` §2.2.

## La règle, sur un exemple

Avant D58, le nombre 1 était écrit deux fois. Une fois dans la base : `LAYOUT.stats = 1`, sauvé dans le fichier avec les nœuds. Une
seconde fois dans le code, sous le nom `PROFIL`, dans chaque fonction de la façade (`self.memory.link(source, PROFIL, …)`). Une base
créée avec `stats: 2` aurait eu sa marge et son PMI entretenus sur la famille 2 par `memory/`, pendant que `accumulate` et `weight`
écrivaient et lisaient la famille 1 : un PMI faux, sans aucune erreur.

Après D58, le nombre n'est écrit qu'une fois, par celui qui crée la base :

```rust
let t = Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 });
```

Ces quatre numéros sont rangés dans la base (`Memory.layout.families`) et tout le code les y relit : `self.families().stats` dans la
façade, `self.layout.families.stats` dans `memory/`. `PROFIL`, `NATURE`, `DERIVE`, `STRUCTURE` et `LAYOUT` n'existent plus. Le test de la
règle : `grep -rwE "PROFIL|NATURE|DERIVE|STRUCTURE|LAYOUT" src` rend zéro ligne.

Trois précisions :

- **`kind` reste à part.** C'est le rôle qui porte la tête d'un composé, un nœud réservé que `new` crée avant tout remplissage. Celui
  qui crée la base ne peut pas le choisir : la façade le fournit, `Layout { families, kind: KIND }`.
- **`projection` a disparu.** Il valait toujours `stats`, et T2.15 exige qu'ils soient égaux. La projection écrit dans `families.stats`.
- **Aucune valeur par défaut.** `Layout`, `Families` et `Memory` n'implémentent plus `Default` : une valeur par défaut serait un choix de
  familles écrit dans le code.

## Ce qui a été fait dans tes fichiers

| Fichier | Ce qui a changé |
|---|---|
| `src/reserved.rs` | Les quatre constantes de famille et `LAYOUT` retirées ; le commentaire sur le sens du compte décrit chaque fonction (`families.stats` : des occurrences…) au lieu d'un numéro. |
| `src/memory/mod.rs` | `Families` (quatre champs) et ses deux fonctions, `declares` et `are_distinct` ; `Layout { families, kind }` ; `Memory` sans `Default` ; `new` et `sparse` passent par `with_nodes`, qui pose chacun de tes huit champs ; `self.layout.stats` devient `self.layout.families.stats` (trois endroits). |
| `src/memory/pmi.rs`, `reads.rs` | `self.layout.stats` devient `self.layout.families.stats` ; le commentaire de `Memory::weight` donne ses exemples en numéros, sans nom de famille. |
| `src/memory/adj.rs`, `nodes.rs` | Deux commentaires seulement. |
| `src/lib.rs` | `pub use memory::Families;` et `Layout` importé ; `new(lang_name, families)` vérifie `families.are_distinct()` et construit `Memory::new(Layout { families, kind: KIND })` ; la fonction `families()`, une ligne ; dans ton `accumulate` et ton `replace`, `PROFIL` devient `stats_family`, lu une ligne avant ; les commentaires des blocs du §3.4.5 que tu avais collés sont ceux de la roadmap à jour. |

Une copie de tes fichiers d'avant la modification est dans `~/.cache/takalaya-e2/d58/user_src_avant_D58/`.

**Le piège d'emprunt, dans `accumulate`.** `self.memory.link(source, self.families().stats, …)` demande `self.memory` en mutable
pendant que l'argument relit `self`. On lit donc d'abord la famille, `let stats_family = self.families().stats;`, puis on appelle
`self.memory.link(source_node_id, stats_family, …)`. Les lectures (`&self` des deux côtés) n'ont pas ce problème.

**Les tests.** Tous les tests créent leurs bases par `Takalaya::new("fr", FAMILIES)`. `FAMILIES` est défini une fois, dans
`code/tests/common/profile.rs`, et chaque fichier de test l'importe avec `use profile::{Profil, FAMILIES};`.

## Ce que je n'ai pas touché : ton travail en cours au §3.4.5

- **`weight`** : ton corps appelle encore `self.memory.weight(source_node_id, role_node_id, target_node_id)`, sans famille. Le
  commentaire dit ce qu'il faut : `self.memory.weight(source_node_id, self.families().stats, role_node_id, target_node_id)`.
- **`links_all`** : l'accolade fermante manque après son `todo!()` ; c'est l'erreur « unclosed delimiter » de `cargo build`.
- **Les fonctions de l'étape 1** sous `links_all` (`links` par chaînes, `closests` par chaînes, l'ancien `notion_count`,
  `global_links_count`, `to_text`) : le §3.4.5 te fait les supprimer et les remplacer. `to_text` ne compile plus
  (elle appelle `self.memory.links(id)`, qui prend maintenant une famille et un rôle) : son nouveau bloc est le dernier du §3.4.5.
- **Une remarque, que je n'ai pas corrigée** : ton `accumulate` et ton `replace` n'appellent pas `self.check_value(role_node_id,
  target_node_id)?`, l'étape 1 de leur commentaire. Sans lui, `accumulate(army, POLARITE, nn, 1)` avec « nn » un mot du texte serait
  accepté ; le test `t2_08` de `code/tests/roles.rs` (ligne 147) le vérifie.

Vérification : une copie de ton code, avec l'accolade ajoutée et les corps du §3.4.5 de la référence à la place de tes `todo!()`,
compile et passe 19 des 20 tests de `tests/takalaya.rs`. Ton `memory/` et tes changements D58 sont donc corrects.

## Trois erreurs de la roadmap 02, corrigées en même temps

Le §3.4.5 supposait que la base avait déjà ses 55 réservés. Ils n'arrivent qu'au pas 4.

- **`notion_count`** utilisait `RESERVED.len()`, un tableau qui n'existe qu'au pas 4 : ton code n'aurait pas compilé. À ce pas,
  `notion_count` rend `self.symbols.notion_count()`. Au pas 4, il devient `self.symbols.notion_count() - RESERVED.len()`, et le pas 4
  porte maintenant ce bloc.
- **Le « Vert quand » du §3.4.5** annonçait 20/20. À ce pas, c'est 19/20 : T1.10 compte 5 notions au lieu de 4, parce que `assoc_s`
  crée « assoc » comme un rôle neuf tant qu'il n'est pas réservé. Il passe au pas 4.
- **Les ids des exemples** (army = 56…) et `allocated` (« une base neuve rend 56 ») sont ceux de la base complète. Mesuré sur une
  base au pas 3.4.5 : army, build, agent, patient, dam reçoivent 1, 2, 3, 4, 5, et `allocated()` vaut ensuite 6. Les deux valeurs
  sont maintenant écrites.

## Où tu reprends

Au **§3.4.5**, à `weight`. Le bloc à copier commence désormais par `families`, déjà écrite dans ton fichier. Rien d'autre n'est
à refaire dans les pas 1 à 3.4.4.

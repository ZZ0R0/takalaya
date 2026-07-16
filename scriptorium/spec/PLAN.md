# Plan de réalisation — Bibliothèque de cours

**Ouvrage** : une éducation complète et accessible à tous, du collège au doctorat, sous forme de cours structurés, multilingue.

**Nature de ce document** : planification exhaustive. Aucun code. Chaque étape indique : objectif, entrées, sorties, procédure, critère de fin, pièges. Le code est écrit par toi, jamais par une IA.

**Nom de code utilisé ici** : `Scriptorium`. À remplacer par le tien.

---

## Table des matières

- [Phase 0 — Verrous à lever avant tout code](#phase-0)
- [Phase 1 — Le schéma (papier)](#phase-1)
- [Phase 2 — La verticale de preuve (un seul cours, bout en bout)](#phase-2)
- [Phase 3 — `knowledge-core` : le cœur Rust](#phase-3)
- [Phase 4 — Le pipeline d'ingestion (Python)](#phase-4)
- [Phase 5 — L'étape IA et le seuil](#phase-5)
- [Phase 6 — L'export vers le dépôt livré](#phase-6)
- [Phase 7 — `knowledge-server` : l'API](#phase-7)
- [Phase 8 — L'interface](#phase-8)
- [Phase 9 — L'application (Tauri)](#phase-9)
- [Phase 10 — Le multilingue](#phase-10)
- [Phase 11 — Passage à l'échelle des sources](#phase-11)
- [Phase 12 — Publication, licences, gouvernance](#phase-12)
- [Phase 13 — Le graphe (différé)](#phase-13)
- [Annexe A — Ordre de travail et jalons](#annexe-a)
- [Annexe B — Registre des décisions](#annexe-b)

---

<a name="phase-0"></a>
## Phase 0 — Verrous à lever avant tout code

Trois décisions bloquent la suite. Elles ne sont pas techniques mais structurantes : chacune change le schéma. Ne commence pas la Phase 1 avant de les avoir tranchées et écrites.

### 0.1 — Verrou A : exercices ou pas ?

Tu as retiré les exercices, puis invoqué Root-Me (qui est fait de validation et de progression). Il faut choisir.

| Option | Ce que ça implique |
|---|---|
| **A1 — Cours seuls** | Une leçon = du contenu. Pas de table d'exercices, pas de progression validée, pas d'état d'apprenant. Le plus simple, le plus rapide, le plus pur. |
| **A2 — Cours + pratique** | Ajoute : entité `Exercice`, correcteur déterministe, état de progression local. Réintroduit tout un sous-système (Phase 8 bis). Rapproche vraiment de Root-Me. |

**Critère de décision** : si tu veux livrer une v1 en quelques mois, prends A1 et laisse la pratique en v2. La structure de A1 n'interdit pas A2 plus tard (un exercice se rattache à une leçon : ajout, pas refonte).

**Ce plan suppose A1.** Les points qui changeraient sous A2 sont signalés par `[A2]`.

### 0.2 — Verrou B : Svelte ou Leptos ?

| Option | Pour | Contre |
|---|---|---|
| **B1 — SvelteKit** | Mûr, rapide à écrire, KaTeX/Shiki triviaux, énorme écosystème. Tu livres. | Deux langages dans le projet. |
| **B2 — Leptos (Rust/WASM)** | Un seul langage du cœur à l'écran. Cohérent avec Tauri. | Plus jeune, moins de composants, rendu maths = plomberie WASM/JS, tu avanceras plus lentement. |

**Ce plan suppose B1.** Les points qui changeraient sous B2 sont signalés par `[B2]`.

### 0.3 — Verrou C : périmètre de la v1

Tu ne peux pas commencer par « tout le savoir ». Choisis **une discipline, un niveau, une langue** pour la v1.

**Recommandation** : *mathématiques, niveau lycée/L1, français*. Raisons : contenu ouvert abondant (OpenStax a des manuels d'algèbre/calcul complets), prérequis très nets (donc bon test de l'épine dorsale), rendu maths = le cas dur du front (autant l'affronter tout de suite plutôt qu'à la fin).

### 0.4 — Mise en place de l'atelier

**Structure du dépôt** (monorepo) :

```
scriptorium/
├── spec/                 ← le schéma, les décisions, les sources élues (Phase 1)
├── core/                 ← crate Rust knowledge-core (Phase 3)
├── server/               ← crate Rust knowledge-server (Phase 7)
├── app/                  ← Tauri (Phase 9)
├── web/                  ← interface (Phase 8)
├── ingest/               ← pipeline Python (Phases 4-5)
└── data/                 ← dépôts SQLite (build + livré), non versionnés
```

**À faire** :
- Workspace Cargo pour `core` + `server`.
- Environnement Python isolé pour `ingest` (venv ou uv).
- `.gitignore` : `data/` exclu du versionnement (les dépôts se reconstruisent).
- Un fichier `spec/DECISIONS.md` : chaque décision structurante y est datée et justifiée. C'est le journal du projet.

**Critère de fin de Phase 0** : les trois verrous sont écrits dans `spec/DECISIONS.md`, le dépôt est initialisé, `cargo build` et l'environnement Python tournent à vide.

---

<a name="phase-1"></a>
## Phase 1 — Le schéma (papier)

**Rappel** : le schéma est un argument. Il décide ce qui pourra être trouvé et pensé. C'est le travail le plus important du projet, et il se fait **sans écrire une ligne de code**.

**Livrable** : `spec/SCHEMA.md`. Pas de SQL, pas de Rust — la description en toutes lettres de chaque entité, de chaque champ, de chaque relation, avec sa justification.

### 1.1 — Les entités à décrire

Pour chacune, tu écris : à quoi elle sert, ses champs (nom, type, obligatoire ou non, contrainte), ses relations, et ce qu'elle **n'est pas** (les confusions à éviter).

#### `Sujet`
L'identité neutre en langue. Un concept, pas un texte.
- Identifiant stable, opaque, jamais réutilisé.
- Lien optionnel vers un identifiant Wikidata (`Q…`) — pour l'ancrage multilingue.
- **N'est pas** : un titre, une page, un texte. Un sujet n'a pas de langue.
- Question à trancher et à écrire : quel type d'identifiant ? (UUID, entier séquentiel, slug ?) Un slug lisible est tentant mais il est *langue-dépendant* — donc mauvais. Prends un identifiant opaque.

#### `Cours`
Une progression complète sur un sujet, avec un début et une fin.
- Identifiant, sujet couvert, niveau (voir 1.2), langue **du contenu** — non : voir la remarque ci-dessous.
- **Décision structurante** : le cours a-t-il une identité neutre (comme le sujet) déclinée en langues, ou est-il directement lié à une langue ?
  - **Recommandation** : identité neutre. Un `Cours` (structure, ordre, prérequis) + des `VersionCours` (langue, titre, description). Sinon tu dupliques toute la structure pour chaque langue et elles divergent.
- **N'est pas** : un article, un ensemble de pages. Un cours est **ordonné**.

#### `Chapitre`
Regroupement ordonné de leçons à l'intérieur d'un cours.
- Identifiant, cours parent, rang (position ordinale).
- Question : les chapitres sont-ils nécessaires en v1, ou une suite plate de leçons suffit-elle ? *Recommandation : garde-les — les manuels sont chapitrés, et l'ingestion sera plus fidèle.*

#### `Leçon`
L'unité atomique d'étude. Ce qu'on lit en une séance.
- Identifiant neutre, chapitre parent, rang.
- **N'a pas de contenu directement** — le contenu vit dans `VersionLeçon`.
- `[A2]` : porterait aussi la liste de ses exercices.

#### `VersionLeçon`
Le contenu réel : `leçon × langue`.
- Leçon, langue (code BCP 47), titre, corps.
- Format du corps : voir 1.3.
- Métadonnées : source d'origine, date d'ingestion, statut (brouillon / relu / publié).

#### `Source`
La provenance. Rien n'entre sans elle.
- Identifiant, titre, auteur/organisme, URL, licence, date de consultation.
- **Obligatoire** : le champ licence. Sans licence claire, la source est inutilisable.

#### `Attribution`
Le lien entre un contenu et sa/ses sources.
- Version de leçon → source(s), avec, si possible, la localisation précise dans la source (chapitre, page, ancre).
- C'est ce qui rend tout auditable. Une `VersionLeçon` sans attribution ne doit pas pouvoir exister.

#### `Prérequis`
L'épine dorsale.
- Une relation dirigée entre deux entités : « pour aborder X, il faut avoir vu Y ».
- **Décision structurante** : les prérequis portent-ils sur les `Sujet`s, les `Cours` ou les `Leçon`s ?
  - Sur les cours : grossier mais suffisant pour la navigation collège→doctorat.
  - Sur les leçons : fin, puissant, mais explosion combinatoire à déclarer.
  - **Recommandation v1** : prérequis **entre cours**, plus, optionnellement, entre leçons *à l'intérieur d'un même cours* (souvent trivial : la leçon n suppose la n-1).
- **Attention** : cette relation forme un **DAG**, pas un arbre. Elle est *séparée* de la hiérarchie de contenance. Ne les mélange jamais dans la même table.

#### `Arbre` (curriculum)
La hiérarchie de rangement : discipline → sous-discipline → niveau → cours.
- Nœud d'arbre : identifiant, parent (nullable pour la racine), sujet ou cours pointé, rang.
- **Un vrai arbre** : un seul parent par nœud.
- La liaison entre arbres se fait par **sujet partagé** (une feuille de A est la racine de B), pas par une arête inter-arbres.

### 1.2 — L'échelle de niveaux

Décide et **écris** une échelle ordonnée, unique, indépendante des systèmes nationaux. Exemple :

```
1. Initiation
2. Collège
3. Lycée
4. Premier cycle (L1–L3)
5. Deuxième cycle (M1–M2)
6. Avancé / recherche
```

Chaque cours porte exactement un niveau. Piège : ne calque pas le système français (« 4ᵉ », « Terminale S ») — il ne se traduira pas et vieillira mal. Une échelle abstraite, avec une table de correspondance vers les systèmes nationaux si tu en as besoin plus tard.

### 1.3 — Le format du corps de leçon

**Décision critique.** Options :

| Format | Pour | Contre |
|---|---|---|
| Markdown étendu | Simple, éditable, diffable, portable | Faible structure sémantique |
| HTML restreint | Riche, direct à afficher | Lourd, dangereux à assainir |
| AST/JSON structuré | Requêtable, robuste | Coûteux à produire et à rendre |

**Recommandation** : **Markdown étendu**, avec des conventions déclarées :
- Maths : LaTeX délimité (`$…$`, `$$…$$`), rendu par KaTeX.
- Blocs typés (définition, théorème, exemple, avertissement) : par une syntaxe de conteneur explicite (par ex. `:::definition`).
- Références internes : une syntaxe stable pour pointer une autre leçon par son identifiant neutre (jamais par son titre — le titre change avec la langue).

Écris la spécification de cette syntaxe dans `spec/FORMAT.md`. C'est un contrat entre l'ingestion (qui la produit) et le front (qui la rend).

### 1.4 — Les invariants

Liste explicite des règles que la base ne doit jamais violer. Elles serviront de tests plus tard.

1. Toute `VersionLeçon` a au moins une `Attribution` vers une `Source` ayant une licence renseignée.
2. Le graphe des `Prérequis` est acyclique.
3. Chaque `Arbre` est un vrai arbre (un parent, pas de cycle).
4. Les rangs (chapitre, leçon) sont contigus et sans doublon dans leur parent.
5. Aucun contenu n'existe sans identité neutre correspondante.
6. Aucun champ de la base ne contient un jugement dont la seule caution serait un modèle.

**Critère de fin de Phase 1** : `spec/SCHEMA.md` et `spec/FORMAT.md` sont écrits, complets, relus. Tu peux dessiner à la main le schéma entier sans hésiter. **Aucun code n'a été écrit.**

---

<a name="phase-2"></a>
## Phase 2 — La verticale de preuve

**Objectif** : avant de bâtir l'infrastructure, prouver que la chaîne complète fonctionne sur **un seul cours, à la main**. C'est l'étape que tout le monde saute et qui fait mourir les projets à 6 mois.

### 2.1 — Choisir le cours témoin

Un seul chapitre d'un seul manuel OpenStax dans la discipline de la v1. Ni plus, ni moins.

### 2.2 — Le remplir à la main

Sans pipeline, sans IA, sans code : écris à la main, dans des fichiers, ce que la base devrait contenir pour ce chapitre — sujets, cours, chapitres, leçons, versions, sources, attributions, prérequis, place dans l'arbre.

### 2.3 — Ce que tu cherches

- Est-ce que le schéma tient ? Où ça coince ?
- Combien de leçons pour un chapitre de manuel ? Quelle taille de corps ?
- Quels blocs typés apparaissent réellement ?
- Les prérequis sont-ils déclarables sans ambiguïté ?
- Combien de temps ça t'a pris ? (× le nombre de chapitres visés = ton estimation honnête.)

### 2.4 — Corriger le schéma

Retourne en Phase 1 et amende. C'est normal et attendu. Itère jusqu'à ce que le remplissage manuel ne provoque plus d'exception.

**Critère de fin de Phase 2** : un chapitre entier est décrit à la main, conforme au schéma, sans qu'aucun champ ait dû être inventé ou détourné. Le schéma est gelé (v1).

---

<a name="phase-3"></a>
## Phase 3 — `knowledge-core` : le cœur Rust

**Rappel** : c'est *l'ouvrage*. Le reste (serveur, app, front) n'est que de la plomberie autour. Il ne connaît ni le réseau, ni l'écran, ni l'IA.

### 3.1 — Frontière de responsabilité

**Le cœur fait** : représenter le modèle en types, ouvrir un dépôt SQLite, récupérer, traverser, chercher, valider les invariants.

**Le cœur ne fait pas** : HTTP, HTML, rendu, appels réseau, ingestion, IA.

Un test : si une fonction du cœur a besoin d'internet, elle n'a rien à faire là.

### 3.2 — Le modèle en types

Un module par entité de la Phase 1. Principes :
- **Identifiants fortement typés** : un `IdLeçon` ne doit jamais pouvoir être passé là où on attend un `IdCours`. Utilise des types distincts (newtype), pas des entiers nus. C'est le premier rempart contre les bugs silencieux.
- **États impossibles, non représentables** : si une `VersionLeçon` sans attribution est interdite, le type ne doit pas permettre de la construire. Fais porter l'invariant par le type, pas par un test.
- Les types de lecture et les types d'écriture peuvent différer.

### 3.3 — La couche de stockage

- **SQLite**, un fichier. Bibliothèque : `rusqlite` (direct, sans abstraction) ou `sqlx` (async, requêtes vérifiées à la compilation). *Recommandation : `rusqlite`, plus simple et suffisant — le cœur est en lecture seule côté livraison.*
- **Migrations versionnées** : un répertoire de migrations numérotées, appliquées en ordre, avec une table de version du schéma. Non négociable dès le début, même seul.
- **Activer les clés étrangères** (SQLite ne le fait pas par défaut) : sinon tes invariants relationnels ne sont pas tenus.
- Index à prévoir : sur les parents (chapitre→cours, leçon→chapitre), sur (leçon, langue), sur les deux extrémités des prérequis, sur les nœuds d'arbre.

### 3.4 — Les traversées (les « fonctions »)

Chacune est déterministe et prouvable. Écris-les comme des requêtes récursives SQLite (`WITH RECURSIVE`) encapsulées derrière une fonction Rust typée.

| Fonction | Ce qu'elle fait | Piège |
|---|---|---|
| `chemin_depuis_racine(nœud)` | remonte la chaîne des parents dans l'arbre | s'arrêter à la racine, détecter les cycles |
| `descendants(nœud, profondeur)` | le sous-arbre, borné | **toujours borner** — sinon tu ramènes tout |
| `plan_du_cours(cours)` | chapitres et leçons dans l'ordre | trier par rang, pas par identifiant |
| `prérequis_directs(cours)` | les arêtes sortantes | — |
| `prérequis_transitifs(cours)` | la fermeture transitive | **détecter les cycles** ; si un cycle existe, c'est un bug de donnée, pas un cas à gérer silencieusement |
| `ordre_d_étude(cours)` | tri topologique des prérequis transitifs | échoue explicitement si cycle |
| `arbres_contenant(sujet)` | tous les nœuds pointant ce sujet | c'est ce qui relie les arbres entre eux |

### 3.5 — La recherche

- **FTS5** de SQLite, sur les titres et les corps, **par langue** (une table FTS par langue, ou une colonne de langue filtrée — la première est plus propre car les analyseurs diffèrent).
- Classement : BM25 (fourni par FTS5). Il est déterministe et sa règle est lisible. **Exigence** : l'ordre doit rester explicable et le résultat brut accessible. Pas de classement appris, jamais.
- Prévois le cas des langues sans espaces (chinois, japonais) — à traiter en Phase 10, pas maintenant, mais ne bloque pas le design dessus.

### 3.6 — Le validateur d'invariants

Une fonction qui prend un dépôt et vérifie **tous** les invariants de la section 1.4, en retournant la liste des violations avec leur localisation exacte.

C'est l'outil le plus important du projet. Il tourne :
- en test, sur un dépôt d'exemple ;
- à la fin de chaque ingestion ;
- avant tout export (Phase 6) — un export ne part pas si le validateur rouspète.

### 3.7 — Tests

- Tests unitaires par traversée, sur un dépôt de test construit en mémoire.
- **Un cas de test par invariant, en négatif** : construis une base volontairement invalide et vérifie que le validateur la refuse. C'est ce qui prouve que le validateur sert à quelque chose.
- Un test de non-régression sur le cours témoin de la Phase 2.

**Critère de fin de Phase 3** : le cours témoin, chargé dans SQLite, est interrogeable par toutes les traversées ; le validateur passe ; les tests négatifs échouent comme prévu. Le cœur ne dépend d'aucun réseau.

---

<a name="phase-4"></a>
## Phase 4 — Le pipeline d'ingestion (Python)

**Frontière** : Python vit du côté acquisition. Il écrit dans le **dépôt de construction**, jamais dans le dépôt livré (voir Phase 6).

### 4.1 — Le registre des sources

Un fichier déclaratif (`spec/SOURCES.md` + un fichier de configuration) recensant chaque source élue :

| Champ | Contenu |
|---|---|
| nom | OpenStax — Algebra and Trigonometry |
| type | manuel / programme officiel / référentiel |
| accès | URL, dump, API |
| format | HTML, PDF, EPUB, XML |
| licence | CC BY 4.0 (à vérifier au cas par cas) |
| attribution requise | le texte exact exigé par la licence |
| statut | à ingérer / ingéré / rejeté |

**Rien n'est ingéré sans être dans ce registre.** Vérifier la licence **avant** de télécharger, pas après.

### 4.2 — Les étages du pipeline

Un pipeline en étages, chacun avec ses entrées/sorties sur disque, **rejouable indépendamment**. Ne fais jamais un script monolithique : quand l'étage 4 plante, tu ne veux pas re-télécharger.

```
1. Acquisition    → fichiers bruts, tels quels, jamais modifiés
2. Extraction     → texte + structure brute
3. Normalisation  → format de corps conforme à spec/FORMAT.md
4. Découpage      → chapitres, leçons
5. Rattachement   → sujets, cours, arbre, prérequis   [étage IA — Phase 5]
6. Seuil          → validation, revue humaine         [Phase 5]
7. Dépôt          → écriture en base de construction
```

### 4.3 — Étage 1 : Acquisition

- Télécharger, **jamais transformer**. Le brut reste le brut, sur disque, immuable.
- Enregistrer pour chaque fichier : URL, date, empreinte (hash), taille.
- Respecter `robots.txt`, un `User-Agent` identifiable, une limitation de débit. Tu ne crawles pas le web : tu ingères une source connue, avec politesse.
- Préférer, quand ils existent : les **dumps** et les **API** au scraping HTML. OpenStax, Wikidata, LibreTexts en fournissent.
- Idempotence : ré-acquérir ne doit rien casser (même empreinte = on ne refait rien).

### 4.4 — Étage 2 : Extraction

Selon le format :
- **HTML** : `selectolax` ou `lxml` (rapides), ou `trafilatura` pour l'extraction du contenu principal.
- **PDF** : le cas dur. `pymupdf` pour le texte, mais **attention aux formules mathématiques** — elles sortent en charabia. Si la source existe en HTML ou XML, prends-la ; ne t'inflige pas le PDF pour du contenu mathématique.
- **EPUB/XML** : souvent le meilleur format d'entrée quand la source le propose.

Sortie : du texte avec sa structure (titres, niveaux, blocs), et **la position d'origine conservée** (chapitre, ancre, page) — c'est ce qui alimentera l'attribution fine.

### 4.5 — Étage 3 : Normalisation

Convertir vers le format de corps défini en 1.3.
- Conversion des maths vers LaTeX délimité.
- Reconnaissance des blocs typés (définition, théorème, exemple) — souvent balisés dans la source, à mapper.
- Nettoyage : références internes au manuel d'origine, numérotations, éléments de navigation.

**Écris un validateur de format** : un fichier normalisé qui ne respecte pas `spec/FORMAT.md` est rejeté ici, pas plus loin.

### 4.6 — Étage 4 : Découpage

Manuel → cours ; chapitre du manuel → chapitre ; section → leçon. La correspondance n'est pas toujours 1:1 — écris la règle de découpage que tu appliques, dans `spec/DECISIONS.md`.

**Critère de granularité** : une leçon = ce qui se lit et se digère en une séance. Si une section fait 40 pages, elle se découpe.

### 4.7 — Le dépôt de construction

- **SQLite** au début (simple, suffisant, souverain).
- **PostgreSQL** seulement si tu lances beaucoup de workers concurrents (écritures parallèles) et que SQLite bloque. Ne le fais pas par anticipation.
- Il contient le **désordre assumé** : brouillons, statuts intermédiaires, éléments rejetés, traces de l'IA. Il ne sera **jamais** distribué.

**Critère de fin de Phase 4** : le manuel témoin traverse les étages 1 à 4 sans intervention, produit des leçons normalisées conformes au format, et le tout est rejouable de zéro par une commande.

---

<a name="phase-5"></a>
## Phase 5 — L'étage IA et le seuil

**Le principe qui gouverne toute cette phase** : l'IA fabrique l'artefact ; elle n'habite pas l'artefact. Ce qui entre en base doit être vérifiable **sans elle**.

### 5.1 — Ce que l'IA a le droit de faire

| Tâche | Permis ? | Pourquoi |
|---|---|---|
| Découper un texte en leçons | oui | mise en forme, pas de création |
| Proposer un titre de leçon | oui | reformulation d'un contenu existant |
| Proposer le rattachement à un sujet/cours | oui, **en proposition** | soumis au seuil |
| Proposer des prérequis | oui, **en proposition** | soumis au seuil |
| Traduire une leçon | oui | déplacement, pas création — mais voir Phase 10 |
| Reformuler pour la clarté pédagogique | **prudence** | frontière : reformuler ≠ ajouter |
| Ajouter une explication absente de la source | **non** | c'est de la création de savoir non sourcé |
| Répondre à une question de l'utilisateur | **non** | c'est l'oracle. Jamais dans le produit. |
| Classer/ordonner les résultats de recherche | **non** | classement appris = proscrit |

**La règle opérationnelle** : *l'IA transforme du texte sourcé en texte sourcé mieux rangé.* Toute sortie doit être traçable à un passage d'entrée.

### 5.2 — Architecture de l'étage IA

- **Tâches séparées, pas un méga-prompt.** Une tâche = une transformation (découper / titrer / rattacher / relier). Chacune vérifiable indépendamment.
- **Sortie structurée obligatoire** (JSON strict, schéma déclaré). Pas de prose libre à re-parser.
- **Chaque assertion produite porte l'ancre de son passage source.** Si le modèle ne peut pas indiquer d'où ça vient, c'est qu'il l'a inventé → rejet automatique.
- **Idempotence et cache** : la même entrée + le même prompt = on ne rappelle pas le modèle. Stocke les réponses, indexées par empreinte de l'entrée. Sans ça, le coût explose.
- **Versionnage des prompts** : chaque sortie enregistre quelle version du prompt l'a produite. Sinon tu ne peux pas reconstruire ni comparer.

### 5.3 — Les vérifications automatiques (avant tout humain)

Toute proposition de l'IA passe d'abord par des contrôles **déterministes**. Ce sont eux qui font le gros du tri :

1. **Ancrage** : chaque affirmation renvoie-t-elle à un passage réel du texte source ? (vérification textuelle, pas sémantique : le passage existe-t-il ?)
2. **Non-invention** : le contenu produit contient-il des entités (noms, dates, nombres, formules) absentes de la source ? Signal d'alerte fort.
3. **Conformité de format** : le corps respecte `spec/FORMAT.md` ?
4. **Cohérence structurelle** : les prérequis proposés créent-ils un cycle ? Le rattachement pointe-t-il vers un sujet existant ?
5. **Invariants** : le validateur de la Phase 3.6 accepte-t-il l'ensemble ?

Toute proposition qui échoue est **rejetée**, pas corrigée par une seconde IA.

### 5.4 — Le seuil : la revue humaine

Ce qui passe les vérifications automatiques arrive en **file de revue**. Rien n'entre en base publiée sans passage par cette file.

**Ce qui doit être revu par un humain, sans exception** :
- le rattachement d'un cours dans l'arbre du curriculum ;
- les prérequis (c'est l'épine dorsale — une erreur ici corrompt tous les parcours) ;
- le niveau attribué à un cours ;
- tout contenu signalé par la vérification de non-invention.

**Ce qui peut passer sans revue** (si les contrôles automatiques passent) :
- le découpage en leçons ;
- la normalisation de format.

**Outil de revue** : construis-le tôt, même moche. Une petite interface locale qui affiche, côte à côte, le **passage source** et la **proposition de l'IA**, avec trois boutons : accepter / corriger / rejeter. Sans cet outil, tu ne tiendras pas le rythme et tu seras tenté d'ouvrir la porte en grand. C'est la pièce qui décide si le projet reste honnête.

**Traçabilité** : chaque élément de la base porte son statut (proposé / relu / publié), qui l'a relu, et quand.

### 5.5 — Ce qui est effacé au passage du seuil

Au moment d'entrer dans le dépôt livré (Phase 6), **toute trace du modèle disparaît** : plus de scores de confiance, plus de sorties brutes, plus de métadonnées d'inférence. Ne reste que : le texte, sa source, sa place, ses prérequis. La base livrée doit être indistinguable d'une base saisie à la main.

**Critère de fin de Phase 5** : le manuel témoin est intégralement rattaché, relu, et le validateur passe. Tu peux prendre n'importe quelle leçon de la base et remonter à son passage source en trois clics.

---

<a name="phase-6"></a>
## Phase 6 — L'export vers le dépôt livré

### 6.1 — Deux dépôts, deux natures

| | Dépôt de construction | Dépôt livré |
|---|---|---|
| Contenu | brouillons, rejets, traces IA, statuts | uniquement le publié |
| Écriture | constante (pipeline) | jamais (lecture seule) |
| Distribué | non | oui (serveur + app) |
| Format | SQLite ou PostgreSQL | SQLite, un fichier |

### 6.2 — La procédure d'export

1. Sélectionner tout ce qui est en statut « publié ».
2. Lancer le **validateur d'invariants** (3.6). **Une seule violation = export annulé.** Pas d'exception, jamais.
3. Écrire un SQLite neuf, schéma livré (qui peut être plus simple que celui de construction — pas de colonnes de statut, pas de traces IA).
4. Construire les index FTS.
5. `VACUUM` + `ANALYZE`.
6. Calculer l'empreinte du fichier et l'enregistrer avec un numéro de version.
7. Générer un manifeste : version, date, nombre de cours/leçons, **liste complète des sources et de leurs licences** (obligation légale et morale).

### 6.3 — Versionnement du dépôt

Chaque export est un artefact versionné, immuable, avec son empreinte. L'app télécharge une version ; elle sait laquelle elle a ; elle peut vérifier son intégrité.

**Critère de fin de Phase 6** : une commande produit un fichier SQLite scellé, validé, versionné, avec son manifeste de licences. Le fichier est autonome : il se lit sans le pipeline.

---

<a name="phase-7"></a>
## Phase 7 — `knowledge-server` : l'API

Une **enveloppe mince** autour du cœur. Toute logique qui apparaît ici est une logique qui manque au cœur : remonte-la.

### 7.1 — Conception

- `axum`. Le dépôt livré ouvert en lecture seule.
- **Aucune écriture.** Pas de comptes, pas de sessions, pas de profils. Le serveur ne connaît personne.
- **Aucun journal d'usage identifiant** : pas de traçage de qui lit quoi. La trace de lecture reste sur l'appareil.

### 7.2 — Les routes (esquisse)

| Route | Rend |
|---|---|
| arbre du curriculum, borné en profondeur | les nœuds enfants d'un nœud |
| un cours | ses métadonnées + son plan (chapitres, leçons ordonnés) |
| une leçon dans une langue | le corps + les attributions |
| les prérequis d'un cours | directs et transitifs |
| l'ordre d'étude vers un cours | tri topologique |
| recherche | résultats FTS, avec le score BM25 exposé |
| langues disponibles pour une unité | — |
| manifeste | version du dépôt, sources, licences |

### 7.3 — Points d'attention

- **Toujours borner** : jamais une route qui peut rendre l'arbre entier.
- **Négociation de langue** : la langue demandée n'existe pas toujours. Politique explicite de repli (langue de référence ? erreur ? liste des langues disponibles ?) — à décider et à documenter.
- **Cache HTTP agressif** : le contenu est immuable pour une version de dépôt donnée. `ETag` sur l'empreinte. Tout est cachable.
- Ne rends **jamais** de HTML : uniquement le corps au format déclaré. Le rendu est l'affaire du front (sinon tu dupliques la logique de rendu entre site et app).

**Critère de fin de Phase 7** : toutes les routes répondent sur le dépôt du cours témoin, en lecture seule, sans état, sans journal identifiant.

---

<a name="phase-8"></a>
## Phase 8 — L'interface

**Une seule interface**, écrite une fois, servie par le site *et* embarquée dans l'app. Toute divergence entre les deux est une dette et un mensonge.

### 8.1 — Contrainte d'architecture

L'interface doit pouvoir parler à **deux sources** de manière interchangeable :
- l'API HTTP (mode site) ;
- le cœur embarqué (mode app, via les commandes Tauri).

**Donc** : définis une **couche d'accès unique** derrière une interface abstraite, avec deux implémentations. Le reste de l'interface ne sait pas laquelle est active. Si tu rates ça, tu écriras deux fronts.

### 8.2 — Les vues

| Vue | Contenu |
|---|---|
| Accueil | entrée par discipline / par niveau |
| Navigateur d'arbre | descente dans le curriculum, borné, dépliable |
| Fiche de cours | plan, niveau, prérequis, sources |
| Lecteur de leçon | le contenu — **la vue centrale, celle qui doit être parfaite** |
| Ordre d'étude | le chemin de prérequis vers un cours donné |
| Recherche | résultats FTS, filtrés par langue et niveau |
| Sélecteur de langue | avec indication des langues réellement disponibles |

### 8.3 — Le lecteur de leçon : le point dur

C'est ici que se joue « accessible comme Obsidian ». Exigences :
- **Rendu maths : KaTeX** (plus rapide que MathJax, suffisant). Rendu au chargement, pas à la volée.
- **Code : Shiki** ou équivalent, coloration statique.
- **Blocs typés** stylés (définition, théorème, exemple).
- **Sommaire latéral** du contenu, navigation clavier.
- **Références internes** résolues par identifiant neutre vers la leçon correspondante *dans la langue courante*.
- **Attribution visible** : la source de la leçon, toujours affichée, jamais enterrée.
- **Typographie soignée** : c'est un lieu de lecture longue. Largeur de ligne, interlignage, contraste. Ne néglige pas ça, c'est la moitié de « accessible ».

### 8.4 — L'état local

Ce qui appartient à l'utilisateur reste chez lui : leçons lues, marque-pages, langue préférée. Stocké **localement** (base locale du navigateur en mode site, fichier local en mode app). **Jamais envoyé au serveur.**

`[A2]` : c'est ici que vivrait la progression et l'historique de pratique.

### 8.5 — Accessibilité et portée

- Doit fonctionner sur une connexion lente et un appareil modeste — c'est le sens de « accessible au plus grand nombre ».
- Doit fonctionner **sans JavaScript** pour la lecture, si possible (rendu serveur). Sinon, au minimum, être léger.
- Contraste, navigation clavier, structure sémantique.

`[B2]` : sous Leptos, prévois la plomberie d'appel de KaTeX depuis WASM, et une charge WASM initiale plus lourde à surveiller.

**Critère de fin de Phase 8** : on navigue du curriculum jusqu'à une leçon du cours témoin, les maths sont rendues, la source est affichée, la recherche fonctionne, et la couche d'accès est déjà abstraite (même si une seule implémentation existe).

---

<a name="phase-9"></a>
## Phase 9 — L'application (Tauri)

### 9.1 — Le principe

L'app **embarque le cœur** (`knowledge-core`) et le dépôt SQLite. Pas de serveur, pas de réseau à l'usage. La bibliothèque entière, hors-ligne, dans la poche.

- Les commandes Tauri exposent au front les **mêmes opérations** que l'API HTTP.
- Le front est **le même**, seule l'implémentation de la couche d'accès change.

### 9.2 — La distribution du dépôt

Le dépôt SQLite est volumineux et il grossira. Décide, et documente :
- Est-il **livré avec l'application** (installateur gros, hors-ligne immédiat) ?
- Ou **téléchargé au premier lancement** (installateur léger, premier lancement en ligne) ?
- Ou **par modules** (l'utilisateur télécharge « mathématiques niveau lycée ») ? — *le plus juste à terme, le plus de travail.*

Mise à jour : télécharger la nouvelle version, vérifier l'empreinte contre le manifeste, remplacer.

### 9.3 — Vérification à faire avant de t'engager

**Tauri 2 vise le desktop et le mobile. Le desktop est mûr ; le mobile l'est moins.** Va lire l'état réel du support mobile (dépôt et documentation officiels) **avant** de promettre iOS/Android. Ne me crois pas sur parole, et ne crois pas ta mémoire : vérifie.

Si le mobile n'est pas au niveau, le repli honnête est une **PWA installable** (le site, rendu installable et capable de fonctionner hors-ligne) — moins bien, mais réel.

**Critère de fin de Phase 9** : l'app desktop ouvre le dépôt, fonctionne intégralement hors-ligne, et affiche exactement la même chose que le site.

---

<a name="phase-10"></a>
## Phase 10 — Le multilingue

Toute la structure a été conçue pour ça depuis la Phase 1 (identité neutre ≠ contenu localisé). Cette phase ne fait que l'activer.

### 10.1 — Ce qui est déjà acquis

Une seule structure (arbres, prérequis, ordre) valable pour toutes les langues. Ajouter une langue = ajouter des `VersionLeçon`, **jamais** dupliquer la structure.

### 10.2 — La question de la traduction

C'est une décision de fond, pas technique :

| Option | Conséquence |
|---|---|
| Traduction humaine | lent, cher, irréprochable |
| Traduction par IA, revue par un humain | tenable, et conforme au principe : l'IA *déplace*, elle ne crée pas |
| Traduction par IA, non revue | **rupture du seuil** — du contenu non vérifié entre en base |
| Ingestion de sources natives par langue | idéal quand elles existent (OpenStax en espagnol, etc.) |

**Recommandation** : sources natives quand elles existent ; sinon traduction IA **avec revue**, et **marquer explicitement** le statut de traduction dans l'interface (« traduit automatiquement, relu par X » ou « non relu »). L'honnêteté sur le statut est non négociable.

### 10.3 — Points techniques

- Recherche FTS par langue (analyseurs différents ; langues sans espaces à traiter).
- Repli quand une langue manque : afficher la langue de référence, **en le disant**, plutôt qu'une page vide.
- Interface localisée séparément du contenu (deux systèmes distincts).

**Critère de fin de Phase 10** : le cours témoin existe en deux langues, l'arbre est unique, la bascule de langue conserve la position de lecture.

---

<a name="phase-11"></a>
## Phase 11 — Passage à l'échelle des sources

Le pipeline a fait ses preuves sur une source. On en ajoute.

### 11.1 — Ordre d'ajout recommandé

1. **Les programmes officiels** (Éducation nationale, maquettes de licence) → ils donnent le **squelette** du curriculum : les arbres et les niveaux. Sans eux, tu ranges dans le vide.
2. **Wikidata** → l'identité neutre des sujets et les libellés multilingues.
3. **Un deuxième manuel OpenStax** dans la même discipline → teste la fusion (deux sources, un même sujet).
4. **Une autre discipline** → teste la généralité du schéma.
5. **LibreTexts, MIT OCW** → volume.

### 11.2 — Le problème qui apparaît à la deuxième source : la fusion

Deux manuels couvrent « les dérivées ». Que fais-tu ?
- Un seul cours, deux sources ?
- Deux cours parallèles au même niveau, l'utilisateur choisit ?
- Un cours de référence, l'autre en alternative ?

**Décide et écris-le.** C'est la question la plus difficile du projet à l'échelle, et elle n'a pas de bonne réponse universelle. *Suggestion : plusieurs cours peuvent couvrir le même sujet ; le sujet est le point de convergence, pas le cours.* Cela évite d'avoir à fusionner des contenus (opération dangereuse et coûteuse).

### 11.3 — Industrialisation

- Un ingesteur **par source**, isolé, avec ses tests.
- Un socle commun (acquisition, normalisation, seuil) partagé.
- Un tableau de bord de l'avancement : sources ingérées, cours publiés, en revue, rejetés.

**Critère de fin de Phase 11** : trois sources ingérées, une discipline complète pour un niveau, le validateur passe sur l'ensemble.

---

<a name="phase-12"></a>
## Phase 12 — Publication, licences, gouvernance

### 12.1 — Les licences : à traiter sérieusement, pas en dernier

- **Chaque source** a sa licence, enregistrée, avec le texte d'attribution exigé.
- **CC BY-SA est contaminant** : si tu ingères du Wikipédia/Wikiversité (CC BY-SA), l'œuvre dérivée doit être partagée sous la même licence. **Vérifie la compatibilité entre tes sources avant de les mélanger dans une même leçon.** Mélanger du CC BY-SA et du contenu incompatible dans un même corps est une faute juridique et morale.
- Le plus sûr : **ne pas mélanger plusieurs licences dans une même leçon**. Une leçon = une source principale = une licence.
- Page de licences publique, générée depuis le manifeste, jamais écrite à la main.

### 12.2 — La licence de ton propre travail

Deux choses distinctes :
- **Le code** (cœur, serveur, front, pipeline) : ta licence. AGPL si tu veux la réciprocité (cohérent avec ta ligne).
- **Le contenu structuré** (arbres, prérequis, rattachements — *ton* labeur propre) : une licence ouverte, sinon le but même du projet est trahi. CC BY-SA ou CC0 selon que tu veux ou non la réciprocité.

### 12.3 — Hébergement

- Le site : contenu statique + API en lecture seule. Extrêmement peu coûteux, cachable de bout en bout.
- Les artefacts de dépôt : téléchargeables, avec leurs empreintes.
- Les dumps : publie le dépôt SQLite en téléchargement libre. C'est la garantie qu'il survivra à toi.

### 12.4 — Gouvernance de la contribution (le vrai enjeu à long terme)

Le projet ne tient pas si tu es seul. Prépare :
- Comment un humain propose une correction ? (le contenu vient de sources, mais les arbres, prérequis et niveaux sont *ton* jugement — donc discutables)
- Qui relit ? Comment on accepte ?
- Le schéma est un argument : il doit rester **révisable**, donc discutable publiquement.

**Critère de fin de Phase 12** : le site est en ligne, la page de licences est exacte, le dépôt est téléchargeable, et un tiers peut reconstruire le projet depuis les sources et le code.

---

<a name="phase-13"></a>
## Phase 13 — Le graphe (différé)

**Ne pas faire avant la Phase 12.** C'est une vue de fin.

Le graphe n'est pas à construire : il **existe déjà**, comme union des arbres par sujets partagés, plus les prérequis. Cette phase ne fait que le *rendre visible*.

- **Jamais le graphe entier.** Vue par voisinage (ego-graphe), à N sauts, extensible au clic.
- Rendu : `d3-force` pour les petits voisinages ; `sigma.js` si ça grossit.
- Ce que ça apporte réellement : voir qu'un sujet appartient à plusieurs arbres — c'est là que la vue de graphe dit quelque chose que l'arbre ne dit pas.

---

<a name="annexe-a"></a>
## Annexe A — Ordre de travail et jalons

L'ordre est **strict**. Chaque jalon est une chose qui marche, pas une couche technique.

| Jalon | Contenu | Ce que tu peux montrer |
|---|---|---|
| **J0** | Phase 0 | les décisions sont écrites |
| **J1** | Phases 1–2 | le schéma tient sur un vrai chapitre, à la main |
| **J2** | Phase 3 | le cœur interroge le cours témoin ; le validateur mord |
| **J3** | Phases 4–6 | une source entre par le pipeline et ressort en dépôt scellé |
| **J4** | Phases 7–8 | **on lit une leçon dans un navigateur** ← le premier jalon visible |
| **J5** | Phase 9 | la même chose, hors-ligne, dans une app |
| **J6** | Phase 10 | deux langues, une structure |
| **J7** | Phase 11 | une discipline complète |
| **J8** | Phase 12 | en ligne, licencié, téléchargeable |
| **J9** | Phase 13 | le graphe |

**Le piège à éviter absolument** : commencer par le front parce que c'est gratifiant. Le schéma d'abord. Toujours.

**Le second piège** : bâtir tout le pipeline avant d'avoir lu une seule leçon à l'écran. J4 doit arriver tôt, même sur trois leçons — parce que c'est lui qui te dira si le format de corps est le bon, et il est bien plus coûteux de le changer après 10 000 leçons.

---

<a name="annexe-b"></a>
## Annexe B — Registre des décisions

À tenir dans `spec/DECISIONS.md`. Format : date, décision, alternatives écartées, raison. Les décisions déjà identifiées, à trancher :

| # | Décision | Statut |
|---|---|---|
| D1 | Exercices : A1 (cours seuls) ou A2 (avec pratique) | **ouvert** |
| D2 | Front : SvelteKit ou Leptos | **ouvert** |
| D3 | Périmètre v1 : discipline, niveau, langue | **ouvert** |
| D4 | Type d'identifiant des entités neutres | à trancher en Phase 1 |
| D5 | Cours : identité neutre + versions, ou lié à une langue | recommandé : identité neutre |
| D6 | Chapitres : conservés ou suite plate de leçons | recommandé : conservés |
| D7 | Prérequis : entre cours, entre leçons, ou les deux | recommandé : entre cours (v1) |
| D8 | Échelle de niveaux : la liste exacte | à écrire en Phase 1 |
| D9 | Format du corps de leçon | recommandé : Markdown étendu + LaTeX |
| D10 | Règle de découpage manuel → cours/chapitres/leçons | à écrire en Phase 4 |
| D11 | Dépôt de construction : SQLite ou PostgreSQL | recommandé : SQLite d'abord |
| D12 | Politique de repli quand une langue manque | à trancher en Phase 7 |
| D13 | Distribution du dépôt dans l'app : embarqué, téléchargé, ou par modules | à trancher en Phase 9 |
| D14 | Traduction : humaine, IA+revue, ou sources natives | recommandé : natives, sinon IA+revue |
| D15 | Fusion : que faire quand deux sources couvrent le même sujet | à trancher en Phase 11 |
| D16 | Licence du code / licence du contenu structuré | à trancher en Phase 12 |

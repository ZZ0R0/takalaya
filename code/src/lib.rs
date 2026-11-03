//! takalaya — la mémoire longue durée de Cortex.
//!
//! Trois couches, du bas vers le haut :
//! - `symbols` : la table chaîne ↔ entier (B1). FAIT.
//! - `memory`  : le graphe, **en entiers uniquement**, gardien de SES invariants
//!   (réflexif, poids négatif → `MemoryError`). À ÉCRIRE.
//! - `Takalaya` (ici, dans lib.rs) : la **fusion** des deux, MINCE — elle traduit
//!   chaîne ↔ id, délègue, présente (tri lisible, forme texte, disque). Aucune
//!   validation en propre : `TakalayaError` fusionne `SymbolError` et `MemoryError`
//!   par `#[from]`, plus Io/Corrupt (le disque). À ÉCRIRE.
//!
//! Le contrat public est dans `tests/takalaya.rs` (T1.1 à T1.21) ; la marche à suivre
//! pour le remplir, pas à pas, dans `../roadmap/01-noyau.md`.

// D103 : l'allocateur du module, au choix à la compilation (`--features mimalloc` ou `--features jemalloc`) ; sans feature, celui du
// système. Il ne sert qu'aux allocations de Rust : Python garde le sien.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(all(feature = "jemalloc", not(feature = "mimalloc")))]
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

pub mod archive;
pub mod batch;
pub mod calque;
pub mod export;
pub mod ids;
pub mod layer;
pub mod memory;
pub mod night;
pub mod render;
pub mod reserved;
pub mod schema;
mod sorted;
mod file_writer;
pub mod symbols;
pub mod version;
pub mod exits;
pub mod form;
pub mod neighbors;
pub mod lines;
pub mod tutors;
pub mod vectors;
pub mod archive_version;
pub mod walk;
#[cfg(feature = "python")]
pub mod python;

use rkyv::{Archive, Deserialize, Serialize, from_bytes};
use rustc_hash::FxHashMap;
use std::path::Path;
use thiserror::Error;

use ids::IdSpace;
pub use memory::Families; // D58 : Cortex et les tests construisent leurs familles
use memory::{Layout, Memory, MemoryError, Skeleton};
pub use reserved::*;
use symbols::{SymbolError, Symbols};

pub type NodeId = u32;
pub type Depth = u32;
pub type Count = u32;
pub type PMI = f32;
pub type LangId = u16;
pub type LabelId = u32;

pub const ALPHA: f64 = 0.75;

/// Les 39 noms réservés (D84, D87), dans l'ordre de leurs ids : le premier reçoit l'id 1, le dernier l'id 39. Chaque constante de
/// `reserved.rs` vaut la position de son nom ici (KIND = 1 ↔ "kind", DANS = 11 ↔ "dans", REGLE = 18 ↔ "règle", OFFICE_MESURE = 38 ↔
/// "office:mesure"). Le vocabulaire d'un corpus (la prose, Python) n'est pas ici : ce sont des données de son schéma.
pub const RESERVED: [&str; 39] = [
    // le squelette 1..=7
    "kind",
    "est",
    "réservé",
    "notion",
    "composé",
    "rôle",
    "nombre",
    // les calques 8..=14
    "calque",
    "type",
    "schéma",
    "dans",
    "importe",
    "rang",
    "octet",
    // ce que la nuit écrit 15..=17
    "≈",
    "instance",
    "exception",
    // la règle et ses parties 18..=23 (D79)
    "règle",
    "sorte",
    "cible",
    "au_moins",
    "au_plus",
    "pour",
    // les sortes de règle 24..=32 (D82)
    "contient",
    "accepte",
    "ordonné",
    "vers",
    "parmi",
    "invisible_depuis",
    "puis",
    "par_tête",
    "office",
    // les offices 33..=38 (D83)
    "office:négation",
    "office:hyperonyme",
    "office:supérieur",
    "office:inférieur",
    "office:axe",
    "office:mesure",
    // la sorte de règle `rendu` 39 (D87)
    "rendu",
];

// La struct `Takalaya { symbols, memory }`, l'enum `TakalayaError` (la fusion) et la
// persistance s'écrivent ici — roadmap/01-noyau.md, pas 6 à 9.

#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError {
    #[error(transparent)]
    Symbol(#[from] SymbolError),
    #[error(transparent)]
    Memory(#[from] MemoryError),
    #[error("entrée/sortie : {0}")]
    Io(String),
    #[error("fichier illisible : {0}")]
    Corrupt(String),
    #[error("valeur non numérique : {0}")]
    NotANumber(String),
    #[error("famille déclarée par la base, à écrire par sa fonction : {0}")]
    DeclaredFamily(u8),
    // ── étape 11 : les calques (D63, D64) ──
    #[error("#{0} n'est pas un calque")]
    NotACalque(NodeId),
    #[error("ranger #{0} là fermerait un cycle de calques")]
    Cycle(NodeId),
    #[error("#{node} est déjà dans le calque #{calque}")]
    AlreadyInCalque { node: NodeId, calque: NodeId },
    // ── étape 11 : les schémas (D67, D68) ──
    #[error(transparent)]
    Schema(#[from] schema::SchemaError),
    #[error("#{0} n'est pas un schéma")]
    NotASchema(NodeId),
    #[error("#{0} n'est pas une sorte de règle (contient, accepte, ordonné, vers, parmi, invisible_depuis, puis, par_tête, office) ni une règle")]
    NotARule(NodeId),
    #[error("#{0} n'est pas une entrée de schéma (un type ou un rôle), ou pas de la même nature")]
    NotASchemaEntry(NodeId),
    // ── étape 11 : les versions, les étendues, le rendu (D69, D70) ──
    #[error("aucune version ouverte sous le numéro {0}")]
    NoVersion(u32),
    // ── D112 : les ids propres d'une version ──
    #[error("{0} versions à ids propres sont déjà ouvertes : en jeter une")]
    NoIdSlot(u32),
    #[error("la version {0} a épuisé ses ids propres")]
    VersionIdsExhausted(u32),
    // ── D111 : revenir à une étape gardée ──
    #[error("la version {version} n'a que {steps} étapes gardées : pas d'étape {step}")]
    NoStep { version: u32, step: usize, steps: usize },
    #[error("#{node} est hors du sous-arbre du calque #{calque}, où la version est posée")]
    OutsideVersion { calque: NodeId, node: NodeId },
    #[error("le calque #{0} n'a pas de texte source")]
    NoSource(NodeId),
    #[error("#{0} n'a ni nom ni étendue : son texte est à écrire par Cortex")]
    NoText(NodeId),
    #[error("étendue #{node} [{start}, {end}) hors du texte, à l'envers, ou qui coupe un caractère")]
    BadSpan { node: NodeId, start: u32, end: u32 },
    // ── D74 : les occurrences ──
    #[error("#{node} est déjà l'occurrence de cette forme lue à l'octet {start}, avec une autre étendue")]
    OccurrenceTaken { node: NodeId, start: u32 },
    // ── D76 : un nom de schéma porté par un type ET un rôle, cherché sans dire la nature ──
    #[error("le nom « {text} » désigne plusieurs nœuds dans le calque #{calque} ({candidates:?}) : dire la nature cherchée (type ou rôle)")]
    AmbiguousName { text: String, calque: NodeId, candidates: Vec<NodeId> },
    // ── D129 : l'écriture par lots nommés ──
    #[error("l'opération {0} du lot n'a pas d'id (refusée, sans id, ou pas encore écrite)")]
    BatchReference(usize),
    // ── D147 : les vecteurs ──
    #[error("dimension de vecteur {0} : attendue entre 1 et 4096 (le plan : 64 à 256)")]
    BadVectorDimension(u32),
    #[error("les vecteurs de cette base ont d = {expected}, pas {got}")]
    VectorDimension { expected: u32, got: u32 },
    #[error("la matrice a {values} valeurs pour {ids} ids : pas un multiple entier, ou pas la dimension de la base")]
    VectorShape { ids: usize, values: usize },
    // ── D149 : une version posée sur une archive ──
    #[error("l'archive est en lecture seule : la version {0} s'exporte (version_operations), elle ne se consolide pas")]
    ReadOnlyArchive(u32),
}

/// Ce que la nuit rapporte (étape 8) : le nombre d'alias fusionnés, d'arêtes ≈ écrites, de schémas, d'exceptions, de motifs posés.
#[derive(Debug, Default)]
pub struct NightReport {
    pub aliases: usize,
    pub similar_edges: usize,
    pub schemas: usize,
    pub exceptions: usize,
    pub motifs: usize,
    /// Étape 11 (D72) : le nombre de calques racines dont le profil du sous-arbre a été rangé.
    pub subtree_counts: usize,
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Takalaya {
    ids: IdSpace,
    pub(crate) symbols: Symbols,
    pub(crate) memory: Memory,
    /// La langue des textes (D55) : la table où une chaîne nue est cherchée. Fixée par `new`, sauvée avec la base.
    pub(crate) lang: LangId,
    /// Les alias du jour (D49, étape 8) : « voiture → auto », résolus par `resolve`, fusionnés physiquement par `night`.
    #[rkyv(with = sorted::Sorted)]
    alias: FxHashMap<NodeId, NodeId>,
    /// Les versions ouvertes (étape 11, D69) : des piles de deltas posées sur un calque, de la journée ; jamais sauvées (`Skip` :
    /// une base rechargée n'a aucune version ouverte).
    #[rkyv(with = rkyv::with::Skip)]
    versions: FxHashMap<version::VersionId, version::Version>,
    /// Les ids de la prose (D84), gardés par `prose()` : un cache, pas une donnée (non sauvé ; `prose_ids` les relit par leurs noms).
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) prose_cache: Option<schema::Prose>,
    /// Les règles résolues (D86) : un cache, pas une donnée (non sauvé, vidé à toute écriture qui change une résolution).
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) rule_cache: schema::RuleCache,
    /// Le cache des noms d'une session d'écriture (D129) : clé choisie par l'appelant → id, rempli par `write_batch` (`Name::Cached`).
    /// Jamais sauvé (`Skip` : une base rechargée l'a vide), vidé par la nuit quand elle fusionne des alias.
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) name_cache: FxHashMap<Box<str>, NodeId>,
    /// L'index des mots des noms (D139) : un cache, pas une donnée (non sauvé ; refait quand la langue des textes a reçu des étiquettes).
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) word_cache: std::sync::Mutex<Option<form::WordIndex>>,
    /// Les vecteurs des nœuds (D147) : une table à côté de la base (`<base>.rkyv.vecteurs`), jamais dans le `.rkyv` (`Skip`) ; chargée
    /// par `load` si le fichier existe, écrite par `save` si elle est là.
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) vectors: Option<vectors::Vectors>,
}

impl Takalaya {
    /// Une base neuve dont les textes sont en `lang_name` (D55), et dont les arêtes sont rangées selon `families`
    /// (D58) : les deux sont des choix de celui qui remplit la base, sauvés avec elle ; aucun n'a de valeur par défaut.
    /// La table 0 « vocabulaire » (remplie au pas 4), puis la table 1, la langue des textes.
    pub fn new(lang_name: &str, families: Families) -> Takalaya {
        assert_ne!(
            lang_name, VOCABULARY_NAME,
            "« {VOCABULARY_NAME} » est la table du vocabulaire, pas une langue de textes"
        );
        assert!(
            families.are_distinct(),
            "deux fonctions de famille partagent un numéro : {families:?}"
        );
        let mut symbols = Symbols::new();
        let vocabulary_lang_id = symbols.lang_id_or_create(VOCABULARY_NAME); // la PREMIÈRE table créée : 0
        debug_assert_eq!(vocabulary_lang_id, VOCABULARY);
        let lang = symbols.lang_id_or_create(lang_name); // 1
        // la DISPOSITION : les familles reçues du remplisseur, et le rôle de tête du vocabulaire (D58)
        let mut takalaya = Takalaya {
            ids: IdSpace::new(),
            symbols,
            memory: Memory::new(Layout {
                families,
                kind: KIND,
                anchor: DANS,
                occurrence: OCTET,
                rule: REGLE,
            }),
            lang,
            alias: FxHashMap::default(),
            versions: FxHashMap::default(),
            prose_cache: None,
            rule_cache: schema::RuleCache::default(),
            name_cache: FxHashMap::default(),
            word_cache: std::sync::Mutex::new(None),
            vectors: None,
        };
        // les 39 réservés, ids 1..=39 dans l'ordre de RESERVED (pas notion_in : NOTION n'existe pas encore)
        for reserved_name in RESERVED {
            let node_id = takalaya.ids.next();
            takalaya.memory.touch(node_id);
            takalaya
                .symbols
                .bind(VOCABULARY, reserved_name, node_id)
                .unwrap();
        }
        // leurs natures, une fois les 39 créés : une arête exige que sa cible existe
        for node_id in 1..=RESERVED_COUNT {
            // `réservé` ne peut pas se déclarer lui-même : ce serait l'arête 3 → 3 (Reflexive)
            if node_id != RESERVE {
                takalaya.declare(node_id, RESERVE).unwrap();
            }
            if is_reserved_role(node_id) {
                takalaya.declare(node_id, ROLE).unwrap();
            }
        }
        takalaya
    }

    // ══ 1. RÉSOUDRE : le SEUL endroit où une chaîne entre (D56) ══════════════════════════
    /// Un MOT de la langue des textes → son id, créé s'il manque (le tampon).
    pub fn intern(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
        self.notion_in(self.lang, text)
    }

    /// Un mot de la langue des textes → son id, sans rien créer.
    pub fn id(&self, text: &str) -> Option<NodeId> {
        self.symbols.id_in(self.lang, text)
    }

    /// Un NOM DE RÔLE → son id dans le vocabulaire, créé s'il manque (la déclaration `rôle` : pas 4).
    pub fn role(&mut self, name: &str) -> Result<NodeId, TakalayaError> {
        let node_id = self.notion_in(VOCABULARY, name)?;
        if !self.has_nature(node_id, ROLE) {
            self.declare(node_id, ROLE)?;
        }
        Ok(node_id)
    }

    /// Un nom du vocabulaire (rôle, nature, valeur de portée, comparateur) → son id, sans rien créer.
    pub fn vocabulary_id(&self, name: &str) -> Option<NodeId> {
        self.symbols.id_in(VOCABULARY, name)
    }

    /// Le nom affiché : l'étiquette dans la langue des textes, sinon la première étiquette.
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        self.symbols
            .name_in(node_id, self.lang)
            .or_else(|| self.symbols.name(node_id))
    }

    fn role_name(&self, role_node_id: NodeId) -> &str {
        self.name(role_node_id).unwrap_or("?")
    }

    /// Le nom de la langue des textes.
    pub fn text_lang(&self) -> &str {
        self.symbols.lang_name(self.lang)
    }

    // ══ 2. ÉCRIRE et 3. LIRE, par ids : §3.4.5 — les fonctions de l'étape 1 ci-dessous sont à remplacer ══

    // ════ la disposition de la base ════

    /// families — À quoi ça sert : les numéros de famille de cette base, choisis par celui qui l'a remplie, à sa création (D58).
    /// Toute fonction de la façade qui parle à `Memory` y lit sa famille : aucune n'en écrit le numéro.
    /// Exemple : après `Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 })`, `families().stats` vaut 1 ;
    /// une base rechargée par `load` rend les mêmes quatre numéros, lus dans le fichier.
    /// Ce qu'elle fait : rend `self.memory.layout().families` (`Families` est `Copy`).
    pub fn families(&self) -> Families {
        self.memory.layout().families
    }

    // ════ les natures (pas 4) : une arête (famille nature, EST, nature) ════

    /// declare — À quoi ça sert : écrire « ce nœud est un … ». C'est la seule façon de poser une nature ; rien ne la retire.
    /// Exemple : `declare(build, verbe)` écrit (nature, est, verbe) dans la table sortante de build, et le miroir dans la table entrante
    /// de verbe. `declare(RESERVE, RESERVE)` est refusé par `MemoryError::Reflexive`.
    /// Ce qu'elle fait : lit la famille des natures avant l'emprunt mutable de `self.memory` ; si le nœud est une entrée de schéma et la
    /// nature n'est pas du noyau (un héritage, D81), vide le cache des règles ; puis écrit l'arête de compte 1.
    fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError> {
        let nature_family = self.families().nature;
        if nature_node_id > RESERVED_COUNT && schema::is_schema_entry(&self.memory, node_id) {
            self.forget_rules(); // un héritage entre entrées de schéma (D81) change les règles résolues
        }
        self.memory
            .link(node_id, nature_family, EST, nature_node_id, 1)
    }

    /// has_nature — À quoi ça sert : « ce nœud est-il un … ? », pour une notion (par son arête) comme pour un composé (par sa tête).
    /// Exemple, dans une base de prose (`p = prose()`) : `has_nature(build, p.verbe)` vrai (l'arête existe) ; `has_nature(e,
    /// p.evenement)` vrai : `e` n'a aucune arête de nature, mais sa tête `build` est un verbe et `événement` porte la règle
    /// `par_tête{verbe}` (D82) ; `has_nature(e, COMPOSE)` vrai : `e` a une tête ; `has_nature(army, p.evenement)` faux ;
    /// `has_nature(e, ROLE)` faux : rôle ne se déduit pas.
    /// Ce qu'elle fait : `schema::is_nature` sur la base, les règles `par_tête` lues par le cache (D86).
    fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
        schema::is_nature(&self.memory, &self.cached_resolver(), node_id, nature_node_id)
    }

    /// is — À quoi ça sert : la même question que `has_nature`, pour Cortex.
    /// Exemple : `is(57, NOTION)` est vrai (army a été créé par `intern`) ; `is(59, ROLE)` est vrai ; `is(57, ROLE)` est faux.
    /// Ce qu'elle fait : rend `self.has_nature(node_id, nature_node_id)`.
    pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
        self.has_nature(node_id, nature_node_id)
    }

    /// members — À quoi ça sert : tous les nœuds qui ont cette nature, triés par id.
    /// Exemple : `members(ROLE)` donne les 23 rôles réservés, puis 59 et 60 (agent, patient) : 25 ids.
    /// Ce qu'elle fait : la tranche (famille nature, EST) de la table entrante de la nature, triée.
    pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId> {
        let mut node_ids = self
            .memory
            .sources(nature_node_id, self.families().nature, EST);
        node_ids.sort();
        node_ids
    }

    /// role_count — À quoi ça sert : le nombre de rôles connus.
    /// Exemple : une base neuve donne 23 ; après `role("agent")`, 24.
    /// Ce qu'elle fait : compte la tranche entrante (famille nature, EST) de ROLE.
    pub fn role_count(&self) -> usize {
        self.memory.sources(ROLE, self.families().nature, EST).len()
    }

    /// roles — À quoi ça sert : la liste des rôles connus, par id croissant (le marcheur de Cortex énumère les sorties d'un nœud
    /// rôle par rôle ; sans cette liste il lisait les rôles dans `to_text()`).
    /// Exemple : une base neuve rend les 23 rôles du vocabulaire ; après `role("agent")`, 24, dont l'id d'agent.
    /// Ce qu'elle fait : la tranche entrante (famille nature, EST) de ROLE, triée.
    pub fn roles(&self) -> Vec<NodeId> {
        let mut node_ids = self.memory.sources(ROLE, self.families().nature, EST);
        node_ids.sort();
        node_ids
    }

    // ════ écrire : par ids, le rôle toujours en argument ════

    /// accumulate — À quoi ça sert : ajouter `count` au lien `source →rôle→ cible` du profil. C'est la seule écriture du
    /// profil, et le rôle est toujours un argument.
    /// Exemple : `accumulate(56, 58, 57, 3)` puis `accumulate(56, 58, 57, 1)` : le compte de army →agent→ build vaut 4.
    /// Dans une base de prose, `accumulate(56, polarité, nn, 1)`, avec « nn » un mot du texte, est refusé par
    /// `Schema(ValueNotAllowed { role: polarité, value: nn })` (la règle `parmi` de `polarité`, D82).
    /// `accumulate(56, 58, 56, 1)` (army agent army) est refusé par `Memory(Reflexive)`, l'erreur de `Memory`.
    /// Ce qu'elle fait : 1. `self.check_value(role_node_id, target_node_id)?` ;
    /// 2. `let stats_family = self.families().stats;` (avant l'appel : voir le piège d'emprunt) ;
    /// 3. `self.memory.link(source_node_id, stats_family, role_node_id, target_node_id, count)?` — le `?` convertit le
    ///    `MemoryError` en `TakalayaError` (le `#[from]` de l'enum) ; 4. rend `Ok(())`.
    pub fn accumulate(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), TakalayaError> {
        self.check_value(role_node_id, target_node_id)?;
        let stats_family = self.families().stats;
        self.memory.link(
            source_node_id,
            stats_family,
            role_node_id,
            target_node_id,
            count,
        )?;
        Ok(())
    }

    /// replace — À quoi ça sert : remplacer le compte d'un lien au lieu de l'ajouter : une correction humaine.
    /// Exemple : après les deux écritures, `replace(56, 58, 57, 10)` : `weight(56, 58, 57)` vaut 10 (pas 13), et
    /// `weight_all(56, 57)` vaut 12 (10 en agent + 2 en patient).
    /// Ce qu'elle fait : comme `accumulate`, avec `self.memory.set(…)` au lieu de `self.memory.link(…)`.
    pub fn replace(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), TakalayaError> {
        self.check_value(role_node_id, target_node_id)?;
        let stats_family = self.families().stats;
        self.memory.set(
            source_node_id,
            stats_family,
            role_node_id,
            target_node_id,
            count,
        )?;
        Ok(())
    }

    /// sleep — À quoi ça sert : le « sommeil » (D38) : recalculer le PMI de toutes les arêtes du profil. Le PMI est rangé
    /// dans chaque arête sortante (`Edge.pmi`) et n'est pas mis à jour à chaque écriture : `sleep` le remet à jour d'un coup.
    /// Exemple : avant `sleep()`, `pmi(56, 58, 57)` rend `Some(0.0)` (jamais calculé) ; après, un nombre (T2.15 vérifie
    /// les quatre valeurs du cours 09).
    /// Ce qu'elle fait : `self.memory.global_pmi_update()` — sans argument : `memory/` lit la famille comptée dans le
    /// `Layout` de la base (`layout.families.stats`, D57, D58).
    pub fn sleep(&mut self) {
        self.memory.global_pmi_update();
    }

    // ════ lire : par ids ════

    /// weight — À quoi ça sert : le compte d'un lien du profil pour UN rôle précis : combien de fois `accumulate` a écrit
    /// `source →rôle→ cible`.
    /// La famille n'est pas un argument : `weight` lit là où `accumulate` écrit, dans la famille comptée. Son numéro est rangé
    /// dans la base (D58) et se relit par `self.families().stats`. Avec les familles des tests (`stats: 1`), `Memory::weight`
    /// reçoit (56, 1, 58, 57) : il cherche l'arête (famille 1, rôle agent, cible build) dans la table sortante d'army.
    /// Le rôle, lui, est un argument : c'est la question de l'appelant (agent ? patient ?). L'appelant l'a résolu avant, par
    /// `role("agent")` ou `vocabulary_id("agent")` (§3.4.4), et `weight` le passe tel quel à `Memory::weight`.
    /// Exemple : `weight(56, 58, 57)` (army agent build) rend `Some(3)` ; `weight(56, 58, 60)` (army agent dam) rend `None`.
    /// Ce qu'elle fait : rend `self.memory.weight(source_node_id, self.families().stats, role_node_id, target_node_id)`.
    pub fn weight(
        &self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
    ) -> Option<Count> {
        self.memory.weight(
            source_node_id,
            self.families().stats,
            role_node_id,
            target_node_id,
        )
    }

    /// weight_all — À quoi ça sert : le compte d'un lien, TOUS rôles additionnés ; le nom le dit.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : `weight_all(56, 57)` (army → build) rend `Some(5)` : 3 en agent + 2 en patient ; `weight_all(56, 60)` rend `None`.
    /// Ce qu'elle fait : rend `self.memory.weight_all(source_node_id, self.families().stats, target_node_id)`.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory
            .weight_all(source_node_id, self.families().stats, target_node_id)
    }

    /// pmi — À quoi ça sert : le PMI rangé dans l'arête d'un rôle précis : à quel point ce lien est plus fréquent que le
    /// hasard (le cours 09). Rempli par `sleep`, ou à chaque écriture à l'étape 10.
    /// Exemple : `pmi(56, ASSOC, 57)` rend `None` : aucun lien `assoc` n'a été écrit ; après `sleep()`, `pmi(56, 58, 57)`
    /// rend un nombre.
    /// Ce qu'elle fait : rend `self.memory.pmi(source_node_id, role_node_id, target_node_id)` — pas de famille : le PMI
    /// n'existe que dans la famille comptée, que `memory/` lit dans le `Layout` (D57, D58).
    pub fn pmi(
        &self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
    ) -> Option<PMI> {
        self.memory
            .pmi(source_node_id, role_node_id, target_node_id)
    }

    /// links — À quoi ça sert : les cibles d'un rôle, avec leurs comptes, les plus fortes d'abord.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Le rôle est un argument, comme pour `weight` : l'appelant l'a résolu par `role` ou `vocabulary_id`, et `links` le passe
    /// tel quel à `Memory::links`.
    /// Exemple : `links(56, 58)` (army, agent) rend `[(57, 3)]` ; `links(56, lieu)` rend `[]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links(source_node_id, self.families().stats, role_node_id))`.
    pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(
            self.memory
                .links(source_node_id, self.families().stats, role_node_id),
        )
    }

    /// links_all — À quoi ça sert : les cibles, tous rôles additionnés, les plus fortes d'abord.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : `links_all(56)` rend `[(57, 5)]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links_all(source_node_id, self.families().stats))`.
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory.links_all(source_node_id, self.families().stats))
    }

    /// links_typed — À quoi ça sert : toutes les sorties du profil d'un nœud AVEC leur rôle, les plus fortes d'abord : ce que
    /// `links_all` additionne par cible, ici détaillé par (rôle, cible). Le marcheur de Cortex en fait ses actions.
    /// Exemple : avec army →agent→ build 3 et army →patient→ destroy 1, `links_typed(army)` rend `[(agent, build, 3), (patient, destroy, 1)]`.
    /// Ce qu'elle fait : `self.memory.links_typed(source, self.families().stats)`, trié par compte décroissant puis par (rôle, cible)
    /// croissants.
    pub fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        let mut edges = self.memory.links_typed(source_node_id, self.families().stats);
        edges.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)).then(left.1.cmp(&right.1)));
        edges
    }

    /// closests — À quoi ça sert : les nœuds dont le profil ressemble à celui de la source, avec leur score, les plus
    /// proches d'abord. Rend tous les candidats : c'est l'appelant qui garde les k premiers (D20).
    /// Exemple : avec math →assoc→ science 2, math →assoc→ calcul 3, physique →assoc→ science 4, physique →assoc→ calcul 1,
    /// `closests(math)` rend `[(physique, 4/3 + 0,75)]` (le score se calcule dans `Memory::closests`, pas 3.3).
    /// Ce qu'elle fait : 1. `let mut results = self.memory.closests(source_node_id);` (la famille vient du `Layout`, D57, D58) ;
    /// 2. trie par score décroissant avec `total_cmp` (un `f32` n'a pas d'ordre total : `cmp` n'existe pas), puis par id
    ///    croissant à score égal ; 3. rend `results`.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut results = self.memory.closests(source_node_id);
        results.sort_by(|left, right| {
            right
                .1
                .total_cmp(&left.1)
                .then_with(|| left.0.cmp(&right.0))
        });
        results
    }

    /// closests_top — À quoi ça sert (D95) : les `k` plus proches, sans construire ni trier toute la liste de `closests`.
    /// Exemple : `closests_top(lynx, 1)` rend `[(cat, 3.42)]`, le premier de `closests(lynx)`.
    /// Ce qu'elle fait : `self.memory.closests_top(source_node_id, k)` : exactement les `k` premiers de `closests` (ordre total).
    pub fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        self.memory.closests_top(source_node_id, k)
    }

    /// notion_count — À quoi ça sert : le nombre de nœuds nommés. Un rôle créé au run (« agent ») compte ; les 55 réservés,
    /// à partir du pas 4, ne comptent pas.
    /// Exemple : une base neuve rend 0 ; après l'exemple, 5 (army, build, dam, agent, patient).
    /// Ce qu'elle fait, À CE PAS : rend `self.symbols.notion_count()`. Au pas 4, quand `new` crée les 55 réservés, elle
    /// devient `self.symbols.notion_count() - RESERVED.len()` : le tableau `RESERVED` n'existe qu'à partir de ce pas.
    pub fn notion_count(&self) -> usize {
        self.symbols.notion_count() - RESERVED.len()
    }

    /// global_links_count — À quoi ça sert : le nombre d'arêtes du profil, dans toute la base.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : après l'exemple, 2 : army →agent→ build et army →patient→ build sont deux arêtes.
    /// Ce qu'elle fait : rend `self.memory.global_links_count(self.families().stats)`.
    pub fn global_links_count(&self) -> usize {
        self.memory.global_links_count(self.families().stats)
    }

    /// allocated — À quoi ça sert : le prochain id libre, pour les tests (« une partie invalide n'a pas consommé d'id »).
    /// Exemple, à ce pas : une base neuve rend 1 ; après l'exemple, 6. Au pas 4, une base neuve rend 56 (les 55 réservés ont
    /// pris 1 à 55) et l'exemple mène à 61.
    /// Ce qu'elle fait : rend `self.ids.allocated()`. C'est un relais d'une ligne : le compteur d'ids est `IdSpace`, dans
    /// `ids.rs`, et son `allocated` est déjà écrit depuis le pas 1.1. `Symbols` ne connaît pas ce compteur : il range des noms.
    pub fn allocated(&self) -> u32 {
        self.ids.allocated()
    }

    /// memory — À quoi ça sert : laisser les tests d'intégration lire la couche du dessous.
    /// Exemple : `t.memory().links_all(56, t.families().stats)` rend les mêmes liens que `t.links_all(56)`, sans le tri.
    /// Ce qu'elle fait : rend `&self.memory`.
    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    /// to_text — À quoi ça sert : la forme lisible de la base, pour un humain qui la relit et pour T1.12 : chaque notion
    /// nommée, triée par nom, et sous elle ses liens du profil, les plus forts d'abord. Elle reste par chaînes : c'est une
    /// sortie, Cortex ne la lit pas.
    /// Exemple : après `assoc_s("math", "science", 2)`, `assoc_s("math", "calcul", 3)`, `accumulate_s("army", "agent", "build", 3)`
    /// et `accumulate_s("army", "patient", "build", 2)`, elle rend ces 12 lignes (mesuré à ce pas) :
    /// `agent` / `army` / `  --agent--> build 3` / `  --patient--> build 2` / `assoc` / `build` / `calcul` / `math` /
    /// `  calcul 3` / `  science 2` / `patient` / `science`.
    /// Une notion sans lien sortant a sa ligne seule (build, calcul). « assoc » a la sienne à ce pas, parce que `assoc_s`
    /// l'a créé comme un rôle neuf ; au pas 4, c'est le réservé n° 2 et `to_text` le saute.
    /// Ce qu'elle fait :
    ///   1. `let mut names: Vec<(NodeId, &str)> = self.symbols.notions().filter_map(|(node_id, _)| self.name(node_id).map(|name| (node_id, name))).collect();`
    ///      — `notions()` donne chaque nœud nommé ; `self.name` prend son nom dans la langue des textes s'il en a un ;
    ///   2. trie `names` par nom : `names.sort_by_key(|&(_, name)| name);` ;
    ///   3. pour chaque `(node_id, name)` : écrit `name` puis `'\n'` ; prend ses arêtes du profil,
    ///      `self.memory.out(node_id).unwrap().family(self.families().stats)` (le `unwrap` est sûr : `notion_in` a fait `touch`,
    ///      donc tout nœud nommé a sa table sortante), et en fait des triplets `Vec<(&str, &str, Count)>` :
    ///      `(self.role_name(key.role()), self.name(key.node).unwrap_or("?"), edge.count)` ;
    ///   4. trie les triplets par compte décroissant, puis par nom de cible croissant (le même `sort_by` que `sorted_by_count`,
    ///      sur `.2` puis `.1`) ;
    ///   5. écrit chaque triplet sur une ligne : `format!("  {cible} {compte}\n")` si le nom du rôle est "assoc" (le format de
    ///      l'étape 1, que T1.12 cherche : « calcul 3 »), `format!("  --{rôle}--> {cible} {compte}\n")` sinon ;
    ///   6. rend le texte.
    pub fn to_text(&self) -> String {
        let mut names: Vec<(NodeId, &str)> = self
            .symbols
            .notions()
            .filter(|&(node_id, _)| node_id > RESERVED_COUNT)
            .filter_map(|(node_id, _)| self.name(node_id).map(|name| (node_id, name)))
            .collect();
        names.sort_by_key(|&(_, name)| name);
        let mut text = String::new();
        for (node_id, name) in names {
            text.push_str(name);
            text.push('\n');
            let mut lines: Vec<(&str, String, Count)> = self
                .memory
                .out(node_id)
                .unwrap()
                .family(self.families().stats)
                .map(|(key, edge)| {
                    (
                        self.role_name(key.role()),
                        self.render(key.node),
                        edge.count,
                    )
                })
                .collect();
            lines.sort_by(|left, right| right.2.cmp(&left.2).then_with(|| left.1.cmp(&right.1)));
            for (role_name, target_name, count) in lines {
                if role_name == "assoc" {
                    text.push_str(&format!("  {target_name} {count}\n"));
                } else {
                    text.push_str(&format!("  --{role_name}--> {target_name} {count}\n"));
                }
            }
        }
        // les composés, par id croissant : l'id, le rendu, le compte
        for compound_node_id in 1..self.ids.allocated() {
            if self.memory.is_compound(compound_node_id) {
                text.push_str(&format!(
                    "#{compound_node_id} = {} {}\n",
                    self.render(compound_node_id),
                    self.memory.compound_count(compound_node_id).unwrap_or(0)
                ));
            }
        }
        // la table des motifs (étape 5), si elle n'est pas vide : les rôles, la tête entre crochets, la confiance
        let motifs = self.motifs();
        if !motifs.is_empty() {
            text.push_str("motifs:\n");
            for (role_node_ids, head_node_id, confidence) in motifs {
                let role_names: Vec<&str> = role_node_ids.iter().map(|&role_node_id| self.role_name(role_node_id)).collect();
                text.push_str(&format!("  {}", role_names.join(" ")));
                if let Some(head_node_id) = head_node_id {
                    text.push_str(&format!(" [{}]", self.render(head_node_id)));
                }
                text.push_str(&format!(" {confidence}\n"));
            }
        }
        text
    }

    /// save — À quoi ça sert : écrire la base dans un fichier (le format rkyv que `load` et `ArchivedView::open` relisent).
    /// Exemple : `t.save(Path::new("/tmp/base.rkyv"))` ; un dossier inexistant rend `Err(Io(…))`.
    /// Ce qu'elle fait (D98, D136) : sérialise DIRECTEMENT dans le fichier : rkyv écrit chaque objet avant ceux qui le désignent, le flux
    /// se fait d'un seul passage, et les octets sont ceux de `to_bytes` (les mêmes positions depuis 0, donc le même remplissage). Avant
    /// D98, tout le fichier était construit en mémoire (un tampon qui grandit par doublement : jusqu'à 2 fois le fichier, 9,3 Go sur une
    /// part de Wikipédia) avant d'être écrit. Depuis D136, les octets vont dans des tampons de 4 Mio qu'un fil à part écrit dans le
    /// fichier pendant que la sérialisation continue (`file_writer::FileWriter`) ; avant, un `BufWriter` de 1 Mio dans le même fil. Et
    /// un second fil trie d'avance les grandes tables de hachage (l'ordre de D132), dans l'ordre où rkyv les écrira, pendant que la
    /// sérialisation écrit ce qui les précède (`sorted::Plan`) : mêmes octets.
    pub fn save(&self, path: &Path) -> Result<(), TakalayaError> {
        let io_error = |error: std::io::Error| TakalayaError::Io(error.to_string());
        let file = std::fs::File::create(path).map_err(io_error)?;
        let mut jobs = Vec::new();
        self.symbols.sorted_jobs(&mut jobs);
        self.memory.sorted_jobs(&mut jobs);
        jobs.extend(sorted::job(&self.alias));
        let plan = sorted::Plan::with_jobs(&jobs);
        std::thread::scope(|scope| {
            let preparing = std::thread::Builder::new().name("takalaya-tri".to_string()).spawn_scoped(scope, || plan.prepare(jobs));
            let serialized = {
                let _installed = preparing.is_ok().then(|| plan.install());   // sans fil de préparation : chaque table se trie à l'écriture
                rkyv::api::high::to_bytes_in::<_, rkyv::rancor::Error>(self, file_writer::FileWriter::new(file))
            };
            let writer = serialized.map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
            writer.finish().map_err(io_error)
        })?;
        // D147 : les vecteurs, dans leur fichier à côté (rien si la base n'en a pas : un fichier existant est laissé tel quel)
        if let Some(vectors) = &self.vectors {
            vectors.save(&vectors::vectors_path(path), self.allocated())?;
        }
        Ok(())
    }

    /// load — À quoi ça sert : relire une base sauvée, entière, en mémoire (pour écrire ; pour lire seulement, `ArchivedView::open`).
    /// Exemple : `Takalaya::load(Path::new("/tmp/base.rkyv"))` ; un fichier tronqué rend `Err(Corrupt(…))`.
    /// Ce qu'elle fait (D98) : lit le fichier directement dans un tampon aligné de sa taille (`AlignedVec::extend_from_reader`), le
    /// valide et le désérialise (`from_bytes`). Avant D98, le fichier était lu dans un `Vec`, puis recopié dans le tampon aligné : deux
    /// fois sa taille en mémoire, et une copie.
    pub fn load(path: &Path) -> Result<Takalaya, TakalayaError> {
        let io_error = |error: std::io::Error| TakalayaError::Io(error.to_string());
        let mut file = std::fs::File::open(path).map_err(io_error)?;
        let length = file.metadata().map_err(io_error)?.len() as usize;
        let mut aligned = rkyv::util::AlignedVec::<16>::with_capacity(length);
        aligned.extend_from_reader(&mut file).map_err(io_error)?;
        let mut snap = from_bytes::<Takalaya, rkyv::rancor::Error>(&aligned)
            .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
        snap.symbols.rebuild_scoped_by_calque(); // D142 : l'index par calque n'est pas sauvé
        let vectors_file = vectors::vectors_path(path);
        if vectors_file.is_file() {
            snap.vectors = Some(vectors::Vectors::open(&vectors_file)?); // D147
        }
        Ok(snap)
    }

    fn notion_in(&mut self, lang_id: LangId, text: &str) -> Result<NodeId, TakalayaError> {
        if text.is_empty() {
            return Err(SymbolError::EmptyName.into());
        }
        if let Some(node_id) = self.symbols.id_in(lang_id, text) {
            return Ok(node_id);
        }
        let node_id = self.ids.next();
        self.memory.touch(node_id);
        self.symbols.bind(lang_id, text, node_id)?;
        self.declare(node_id, NOTION)?;
        Ok(node_id)
    }

    // dans impl Takalaya
    /// À quoi ça sert : créer ou retrouver le composé `tête{rôle: partie, …}`. Rend (l'id, vrai s'il vient d'être créé).
    ///
    /// Exemple : `compound(56, &[(59, 57), (60, 58)], 1)` rend `(61, true)` ; `compound(56, &[(60, 58), (59, 57)], 1)`
    /// rend ensuite `(61, false)`, et `compound_count(61)` vaut 2. `compound(56, &[(59, 999)], 1)` est refusé par `NENode`
    /// et `allocated()` n'a pas bougé. Dans une base de prose, `compound(56, &[(polarité, 57)], 1)` est refusé par
    /// `Schema(ValueNotAllowed { … })` : la valeur d'une polarité est une des valeurs fermées de son rôle (D82).
    ///
    /// Ce qu'elle fait :
    ///   1. pour chaque (rôle, partie) : `self.check_value(rôle, partie)?` (les valeurs fermées, D82) ; une règle de schéma (tête
    ///      `règle`, D79) vide le cache des règles résolues ;
    ///   2. `let skeleton = Skeleton::canonical(&self.memory.layout(), head_node_id, parts);` (la disposition de la base, D58) ;
    ///   3. si `self.memory.find(&skeleton)` rend un id : `self.memory.bump(id, count)?` et rend `Ok((id, false))` ;
    ///   4. sinon, AVANT d'allouer : pour chaque clé du squelette, si `key.node` ou `key.role()` n'existe pas
    ///      (`self.memory.exists`), rend `Err(MemoryError::NENode.into())` ;
    ///   5. `let id = self.ids.next();` ; `self.memory.touch(id);` ; `self.memory.insert_compound(id, skeleton, count)?;` ;
    ///   6. rend `Ok((id, true))`.
    pub fn compound(
        &mut self,
        head_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
        count: Count,
    ) -> Result<(NodeId, bool), TakalayaError> {
        self.check_values(parts)?;
        let skeleton = Skeleton::canonical(&self.memory.layout(), head_node_id, parts);
        if let Some(id) = self.memory.find(&skeleton) {
            self.memory.bump(id, count)?;
            if head_node_id == REGLE {
                self.forget_rules();
            }
            return Ok((id, false));
        } else {
            for key in &skeleton.0 {
                // Ajout du & pour emprunter au lieu de consommer
                if !(self.memory.exists(key.node) && self.memory.exists(key.role())) {
                    return Err(MemoryError::NENode.into());
                }
            }
        }
        let id = self.ids.next();
        self.memory.touch(id);
        self.memory.insert_compound(id, skeleton, count)?;
        if head_node_id == REGLE {
            self.forget_rules();
        }
        Ok((id, true))
    }

    /// À quoi ça sert : le corps commun de `event`, `group` et (étape 4) `quantity` : déclarer la nature de la tête, puis
    /// créer le composé avec un compte de 1.
    ///
    /// Exemple : `head_of_nature(build, p.verbe, &[(agent, army), (patient, dam)])` déclare build verbe (s'il ne l'était pas) et rend
    /// le composé. `head_of_nature(999, p.verbe, …)` est refusé par `NENode` : la tête n'existe pas.
    ///
    /// Ce qu'elle fait :
    ///   1. si `!self.memory.exists(head_node_id)`, rend `Err(MemoryError::NENode.into())` (sans ce test, `declare`
    ///      refuserait aussi, mais l'erreur viendrait d'une écriture de nature, ce qui est moins clair) ;
    ///   2. si `!self.has_nature(head_node_id, nature_node_id)`, `self.declare(head_node_id, nature_node_id)?` ;
    ///   3. rend l'id de `self.compound(head_node_id, parts, 1)?` (le booléen « créé » est jeté).
    fn head_of_nature(
        &mut self,
        head_node_id: NodeId,
        nature_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Result<NodeId, TakalayaError> {
        if !self.memory.exists(head_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if !self.has_nature(head_node_id, nature_node_id) {
            self.declare(head_node_id, nature_node_id)?;
        }
        Ok(self.compound(head_node_id, parts, 1)?.0)
    }

    /// event — À quoi ça sert : écrire une phrase : un composé dont la tête est un verbe (la nature `verbe` de `schéma:prose`, créé au
    /// premier besoin, D84).
    /// Exemple : `event(build, &[(agent, army), (patient, dam)])` rend `e` ; ensuite `is(build, p.verbe)` et `is(e, p.evenement)` sont
    /// vrais (`p = prose_ids().unwrap()`). Une partie peut être un composé : « les scientifiques croient que [la Terre se réchauffe] »
    /// met l'id du composé intérieur en patient (étape 3).
    /// Ce qu'elle fait : `let verbe = self.prose()?.verbe;` puis `self.head_of_nature(verb_node_id, verbe, parts)`.
    pub fn event(
        &mut self,
        verb_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Result<NodeId, TakalayaError> {
        let verbe = self.prose()?.verbe;
        self.head_of_nature(verb_node_id, verbe, parts)
    }

    /// group — À quoi ça sert : écrire un groupe nominal : un composé dont la tête est un nom (la nature `nom` de la prose).
    /// Exemple : `group(army, &[(p.attribut, united_states)])` rend `g` = `army{attribut: united_states}` ; ensuite `is(army, p.nom)` et
    /// `is(g, p.groupe)` sont vrais, et `g` peut être agent d'un `event`.
    /// Ce qu'elle fait : `self.head_of_nature(noun_node_id, self.prose()?.nom, parts)`.
    pub fn group(
        &mut self,
        noun_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Result<NodeId, TakalayaError> {
        let nom = self.prose()?.nom;
        self.head_of_nature(noun_node_id, nom, parts)
    }

    /// À quoi ça sert : chercher un composé sans le créer.
    ///
    /// Exemple : `find(56, &[(60, 58), (59, 57)])` rend `Some(61)` ; `find(56, &[(59, 57)])` rend `None` : une partie de
    /// moins, ce n'est pas la même structure (pour « contient au moins », c'est `matching`, au pas 8).
    ///
    /// Ce qu'elle fait : rend `self.memory.find(&Skeleton::canonical(&self.memory.layout(), head_node_id, parts))`.
    pub fn find(&self, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
        self.memory.find(&Skeleton::canonical(
            &self.memory.layout(),
            head_node_id,
            parts,
        ))
    }

    /// matching — À quoi ça sert : chercher les composés qui contiennent au moins les parties demandées (la subsomption, pas 8).
    /// Exemple : `matching(Some(build), &[(patient, dam)], &[], &[])` rend `[61, 64]` ; étape 11 (D66) : `matching(Some(appel),
    /// &[(argument, a)], …)` rend aussi les appels où `a` est `argument#1` ou `argument#2`.
    /// Ce qu'elle fait : les contraintes (structure, kind, tête), (structure, rôle, partie), (nature, est, nature) ; si un rôle demandé
    /// ou interdit a des rangs, chaque contrainte devient une alternative (`calque::matching_any`, le rôle et ses rangs) ; sinon
    /// `Memory::matching` ; triés par compte décroissant.
    pub fn matching(
        &self,
        head_node_id: Option<NodeId>,
        parts: &[(NodeId, NodeId)],
        forbidden: &[(NodeId, NodeId)],
        natures: &[NodeId],
    ) -> Vec<NodeId> {
        let families = self.families();
        // étape 11 (D66) : un rôle qui a des rangs vaut lui-même et tous ses rangs ; sans rang nulle part, la voie de l'étape 2
        let mut results = if let Some(constraints) = calque::ranked_constraints(&self.memory, head_node_id, parts, forbidden, natures) {
            calque::matching_any(&self.memory, &constraints, &calque::expand_forbidden(&self.memory, forbidden))
        } else {
            let mut constraints: Vec<(u8, NodeId, NodeId)> = Vec::new();
            if let Some(head_node_id) = head_node_id {
                constraints.push((families.structure, KIND, head_node_id));
            }
            for &(role_node_id, part_node_id) in parts {
                constraints.push((families.structure, role_node_id, part_node_id));
            }
            for &nature_node_id in natures {
                constraints.push((families.nature, EST, nature_node_id));
            }
            self.memory.matching(&constraints, forbidden)
        };
        results.sort_by_key(|&compound_node_id| {
            std::cmp::Reverse(self.memory.compound_count(compound_node_id).unwrap_or(0))
        });
        results
    }

    /// À quoi ça sert : la forme lisible d'un nœud, pour afficher et pour les tests : un nom, ou `tête{rôle: partie, …}`.
    ///
    /// Exemple : `render(61)` rend "build{agent: army, patient: dam}" ; `render(57)` rend "army" ; un composé dont une
    /// partie est un groupe rend le groupe entre accolades : "build{agent: army{attribut: united_states}, patient: dam}".
    /// Un id qui n'a ni nom ni tête rend "#" suivi de l'id.
    ///
    /// Ce qu'elle fait :
    ///   1. si `self.name(node_id)` rend un nom, le rend (en `String`) ;
    ///   2. sinon, si `self.memory.head(node_id)` ne rend rien, rend `format!("#{node_id}")` ;
    ///   3. sinon, pour chaque (rôle, partie) de `self.memory.parts(node_id)`, fabrique la chaîne
    ///      `format!("{}: {}", self.role_name(rôle), self.render(partie))` (un appel récursif : la partie peut être un composé) ;
    ///   4. rend `format!("{}{{{}}}", self.render(tête), morceaux.join(", "))` (`{{` et `}}` écrivent une accolade).
    pub fn render(&self, node_id: NodeId) -> String {
        if let Some(name) = self.name(node_id) {
            return name.to_string();
        }
        let Some(head_node_id) = self.memory.head(node_id) else {
            return format!("#{node_id}");
        };
        let rendered_parts: Vec<String> = self
            .memory
            .parts(node_id)
            .into_iter()
            .map(|(role_node_id, part_node_id)| {
                format!(
                    "{}: {}",
                    self.role_name(role_node_id),
                    self.render(part_node_id)
                )
            })
            .collect();
        format!(
            "{}{{{}}}",
            self.render(head_node_id),
            rendered_parts.join(", ")
        )
    }

    // dans impl Takalaya
    /// À quoi ça sert : combien de fois ce composé a été lu. Exemple : 61 rend `Some(1)`, puis `Some(2)` ; 57, `None`.
    /// Ce qu'elle fait : rend `self.memory.compound_count(compound_node_id)`.
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        self.memory.compound_count(compound_node_id)
    }

    /// set_compound_count — À quoi ça sert : fixer le compte d'un composé (une correction humaine) ; à 0, l'événement ne pèse plus
    /// rien sans disparaître. Exemple : `set_compound_count(61, 0)` puis `compound_count(61)` rend `Some(0)` ; sur 57 (army, pas un
    /// composé), refusé par `Memory(NENode)`. Ce qu'elle fait : `self.memory.set_count(compound_node_id, count)?`.
    pub fn set_compound_count(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.memory.set_count(compound_node_id, count)?;
        if self.memory.head(compound_node_id) == Some(REGLE) {
            self.forget_rules(); // une règle retirée ou réactivée (D79)
        }
        Ok(())
    }

    /// À quoi ça sert : distinguer un composé d'une notion. Exemple : 61 vrai ; 57 faux.
    /// Ce qu'elle fait : rend `self.memory.is_compound(node_id)`.
    pub fn is_compound(&self, node_id: NodeId) -> bool {
        self.memory.is_compound(node_id)
    }

    /// À quoi ça sert : le squelette d'un composé, pour le comparer ou le reconstruire. Exemple : 61 rend celui du pas 5, §5.2.
    /// Ce qu'elle fait : rend `self.memory.skeleton_of(compound_node_id)`.
    pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
        self.memory.skeleton_of(compound_node_id)
    }

    /// À quoi ça sert : « est-ce un fait de premier plan ? » (pas 5). Exemple : 61 vrai ; le groupe 63, agent d'un événement, faux.
    /// Ce qu'elle fait : rend `self.memory.is_top_level(compound_node_id)`.
    pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
        self.memory.is_top_level(compound_node_id)
    }

    /// À quoi ça sert : la tête d'un composé. Exemple : 61 rend `Some(56)` ; 57, `None`.
    /// Ce qu'elle fait : rend `self.memory.head(compound_node_id)`.
    pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.memory.head(compound_node_id)
    }

    /// À quoi ça sert : les parties d'un composé, en (rôle, partie), sans la tête. Exemple : 61 rend `[(59, 57), (60, 58)]`.
    /// Ce qu'elle fait : rend `self.memory.parts(compound_node_id)`.
    pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        self.memory.parts(compound_node_id)
    }

    /// À quoi ça sert : les composés où ce nœud tient ce rôle. Exemple : `occurrences(57, 59)` rend `[61]` ; `occurrences(58, 59)`, `[]`.
    /// Ce qu'elle fait : rend `self.memory.occurrences(node_id, role_node_id)`.
    pub fn occurrences(&self, node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        self.memory.occurrences(node_id, role_node_id)
    }

    /// top_level — À quoi ça sert : les phrases de premier plan dont ce verbe est la tête, les plus lues d'abord. C'est ce qui
    /// sépare « des scientifiques croient que la terre se réchauffe » (un fait de premier plan) de « la terre se réchauffe »
    /// (une proposition enchâssée, qui n'est pas affirmée).
    /// Exemple : `top_level(believe)` rend `[b]` ; `top_level(warm)` rend `[]` : `w` existe, mais seulement comme partie de `b`.
    /// Relire la phrase enchâssée fait monter le compte de `w`, pas son plan : `top_level(warm)` reste vide (T3.3).
    /// Ce qu'elle fait : 1. prend `self.memory.occurrences(verb_node_id, KIND)` : tous les composés dont ce verbe est la tête ;
    /// 2. ne garde que ceux pour lesquels `self.memory.is_top_level(id)` est vrai ; 3. les trie par compte décroissant
    /// (`sort_by_key` avec `std::cmp::Reverse(self.memory.compound_count(id).unwrap_or(0))`) ; 4. rend la liste.
    pub fn top_level(&self, verb_node_id: NodeId) -> Vec<NodeId> {
        let mut compound_node_ids: Vec<NodeId> = self
            .memory
            .occurrences(verb_node_id, KIND)
            .into_iter()
            .filter(|&compound_node_id| self.memory.is_top_level(compound_node_id))
            .collect();
        compound_node_ids.sort_by_key(|&compound_node_id| {
            std::cmp::Reverse(self.memory.compound_count(compound_node_id).unwrap_or(0))
        });
        compound_node_ids
    }

    /// depth — À quoi ça sert : la profondeur d'enchâssement d'un composé, pour Cortex (0 : premier plan).
    /// Exemple : `depth(b)` rend `Some(0)` ; `depth(w)` rend `Some(1)` ; `depth(earth)` rend `None` (une notion, pas un composé).
    /// Ce qu'elle fait : rend `self.memory.depth(compound_node_id)`.
    pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
        self.memory.depth(compound_node_id)
    }

    /// detours — À quoi ça sert : les qualificatifs d'un composé (« bleue » dans « la souris bleue »), séparés de ses
    /// participants. Par ids (D56) : l'affichage est à l'appelant, par `render`. Les qualificatifs sont des rôles de la prose
    /// (`attribut`, `quant`, `valeur`, `cmp`, `contexte`) ; une base sans prose n'en a pas.
    /// Exemple : `detours(g)` rend `[(p.attribut, blue)]` ; `detours(b)` rend `[]` (agent et patient sont des participants).
    /// Ce qu'elle fait : les cinq rôles lus par `prose_ids()` (aucun sans prose) ; `self.memory.detours(compound_node_id, &rôles)`.
    pub fn detours(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        let Some(prose) = self.prose_ids() else { return Vec::new() };
        self.memory.detours(compound_node_id, &[prose.attribut, prose.quant, prose.valeur, prose.cmp, prose.contexte])
    }

    /// is_negated — À quoi ça sert : « cette phrase dit-elle le contraire ? ». `fill` (étape 5) exclut les niés de la lecture
    /// et les compte comme des « non ». La négation est un office (D83) : la prose déclare `polarité: non`, un autre corpus la sienne.
    /// Exemple : `is_negated(e)` rend vrai pour `fly{agent: dogs, polarité: non}` ; sur `fly{agent: bird}`, faux ; `étape{statut:
    /// annulée}` vrai si `schéma:recette` déclare l'office.
    /// Ce qu'elle fait : `schema::is_negated_in(&self.memory, composé, &negation_pairs(&self.memory))`.
    pub fn is_negated(&self, compound_node_id: NodeId) -> bool {
        schema::is_negated_in(&self.memory, compound_node_id, &schema::negation_pairs(&self.memory))
    }

    /// prose_part — Ce qu'elle fait : la partie d'un composé au rôle de la prose choisi (rien sans prose, ou sans partie à ce rôle).
    fn prose_part(&self, compound_node_id: NodeId, role_of: fn(&schema::Prose) -> NodeId) -> Option<NodeId> {
        self.memory.part(compound_node_id, role_of(&self.prose_ids()?))
    }

    /// modality — À quoi ça sert : « possible, obligatoire, souhaitable, ou rien » (le rôle `modalité` de la prose).
    /// Exemple : `modality(e)` rend `Some(p.possible)` ; sur `fly{agent: bird}`, rien.
    /// Ce qu'elle fait : la partie au rôle `modalité` (`prose_part`).
    pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.prose_part(compound_node_id, |prose| prose.modalite)
    }

    /// tense — À quoi ça sert : le temps de la phrase : passé, futur, ou rien pour le présent.
    /// Exemple : `tense(e)` rend rien : le présent est l'absence de partie ; sur `fly{agent: bird, temps: passé}`, `Some(p.passe)`.
    /// Ce qu'elle fait : la partie au rôle `temps` (`prose_part`).
    pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.prose_part(compound_node_id, |prose| prose.temps)
    }

    /// aspect — À quoi ça sert : l'aspect de la phrase : en cours, ou rien.
    /// Exemple : sur `warm{agent: earth, aspect: en_cours}`, `Some(p.en_cours)` ; `aspect(e)` rend rien.
    /// Ce qu'elle fait : la partie au rôle `aspect` (`prose_part`).
    pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.prose_part(compound_node_id, |prose| prose.aspect)
    }

    /// quantifier — À quoi ça sert : « tous, certains, aucun ». Il est porté par le groupe, pas par l'événement (D2).
    /// Exemple : `quantifier(g)` rend `Some(p.aucun)` ; `quantifier(e)` rend rien : l'événement n'a pas de partie `quant`.
    /// Ce qu'elle fait : la partie au rôle `quant` (`prose_part`).
    pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId> {
        self.prose_part(group_node_id, |prose| prose.quant)
    }

    /// number — À quoi ça sert : interner un nombre comme une notion, son étiquette étant sa chaîne (« 20 », « 20.5 »), et poser
    /// sa valeur. C'est une fonction de la couche « résoudre » (D56) : elle prend une chaîne.
    /// Exemple : `number("20")` rend 71 et `numeric(71)` vaut 20.0 ; un second `number("20")` rend 71 sans rien changer ;
    /// `number("abc")` rend `Err(NotANumber("abc"))`, et rien n'est interné.
    /// Ce qu'elle fait : 1. convertit `text.trim()` en `f64` par `parse` ; en cas d'échec, rend `NotANumber(text.to_string())`
    ///    AVANT d'interner quoi que ce soit ; 2. `let node_id = self.intern(text)?;` ; 3. si `self.memory.numeric(node_id)` est
    ///    rien : `self.memory.set_numeric(node_id, value)` et `self.declare(node_id, NOMBRE)?` ; 4. rend `Ok(node_id)`.
    pub fn number(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
        let value = text.trim().parse().map_err(|_| TakalayaError::NotANumber(text.to_string()))?;
        let node_id = self.intern(text)?;
        if self.memory.numeric(node_id).is_none() {
            self.memory.set_numeric(node_id, value);
            self.declare(node_id, NOMBRE)?;
        }
        Ok(node_id)
    }

    /// quantity — À quoi ça sert : « 20 kg », « plus d'une heure » : le composé `unité{valeur: n, cmp: c}` (les rôles et la nature
    /// `unité` de la prose). Sa tête est l'unité, donc sa nature `quantité` se déduit (la règle `par_tête{unité}` de `quantité`, D82).
    /// Exemple : `quantity(kg, n20, None)` rend `q` = `kg{valeur: 20}` ; le même appel rend `q` encore (hash-consing) ;
    /// `quantity(heure, n1, Some(p.sup))` rend un autre id, `heure{valeur: 1, cmp: >}` ; `quantity(heure, n1, Some(un mot du texte))`
    /// est refusé par `Schema(ValueNotAllowed { … })` (la règle `parmi` de `cmp`).
    /// Ce qu'elle fait : 1. `let prose = self.prose()?;` ; 2. `let mut parts = vec![(prose.valeur, number_node_id)];` ; 3. si un
    ///    comparateur est donné, ajoute `(prose.cmp, comparateur)` ; 4. rend `self.head_of_nature(unit_node_id, prose.unite, &parts)` :
    ///    la tête est déclarée `unité`, et `compound` vérifie le comparateur avant de créer.
    pub fn quantity(
        &mut self,
        unit_node_id: NodeId,
        number_node_id: NodeId,
        cmp_node_id_opt: Option<NodeId>,
    ) -> Result<NodeId, TakalayaError> {
        let prose = self.prose()?;
        let mut parts = vec![(prose.valeur, number_node_id)];
        if let Some(cmp_node_id) = cmp_node_id_opt {
            parts.push((prose.cmp, cmp_node_id));
        }
        self.head_of_nature(unit_node_id, prose.unite, &parts)
    }

    /// numeric — À quoi ça sert : la valeur d'une notion-nombre, pour Cortex.
    /// Exemple : `numeric(71)` rend `Some(20.0)`.
    /// Ce qu'elle fait : rend `self.memory.numeric(node_id)`.
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.memory.numeric(node_id)
    }

    /// quantities — À quoi ça sert : « qu'a-t-on lu comme poids du lynx ? » : chaque quantité atteinte par ce rôle, avec sa
    /// valeur, son unité, son comparateur éventuel et le nombre de fois où on l'a lue.
    /// Exemple : `quantities(lynx, weight)` rend `[(20.0, kg, None, 3), (25.0, kg, None, 1)]`.
    /// Ce qu'elle fait : chaque cible du lien `lynx →weight→ …` est censée être une quantité, un composé `unité{valeur: nombre, cmp:
    /// comparateur}` posé par `quantity`. Le rôle qui porte le nombre est celui qui joue l'office `mesure` (D83 : `valeur` pour la
    /// prose) ; le comparateur, le rôle `cmp` de la prose. Pour chaque (cible, compte) de `self.memory.links(source, stats, rôle)` :
    ///    1. l'unité est la tête de la cible ;
    ///    2. la valeur est le nombre de sa partie à un rôle de mesure, relu dans la colonne des nombres ;
    ///    3. si l'un des deux manque, la cible n'est pas une quantité : on la saute (`filter_map`, `?`) ;
    ///    4. le comparateur est la partie au rôle `cmp`, un `Option` gardé tel quel (rien sans prose) ;
    ///    5. rend (valeur, unité, comparateur, compte).
    pub fn quantities(
        &self,
        source_node_id: NodeId,
        role_node_id: NodeId,
    ) -> Vec<(f64, NodeId, Option<NodeId>, Count)> {
        let measure_roles = schema::office_roles(&self.memory, OFFICE_MESURE);
        let cmp_role = self.prose_ids().map(|prose| prose.cmp);
        self.memory
            .links(source_node_id, self.families().stats, role_node_id)
            .into_iter()
            .filter_map(|(node_id, count)| {
                let unit = self.memory.head(node_id)?;
                let value = measure_roles.iter().find_map(|&measure_role| self.memory.numeric(self.memory.part(node_id, measure_role)?))?;
                let cmp = cmp_role.and_then(|cmp_role| self.memory.part(node_id, cmp_role));
                Some((value, unit, cmp, count))
            })
            .collect()
    }

    /// mean_quantity — À quoi ça sert : la moyenne pondérée par les comptes, sur la première unité rencontrée. D23 : c'est une
    /// lecture, rien n'est stocké.
    /// Exemple : `mean_quantity(lynx, weight)` rend `Some((21.25, kg))`, c'est-à-dire (20 × 3 + 25 × 1) / 4 ;
    /// `mean_quantity(lynx, height)` rend rien.
    /// Ce qu'elle fait : 1. prend `quantities` ; 2. l'unité de référence est celle de la première (rien s'il n'y en a aucune) ;
    ///    3. sur les quantités de cette unité, cumule la somme des valeurs multipliées par leurs comptes, et la somme des comptes
    ///    (un `fold` sur une paire) ; 4. si la somme des comptes est nulle, rien ; sinon `Some((somme / comptes, unité))`.
    pub fn mean_quantity(
        &self,
        source_node_id: NodeId,
        role_node_id: NodeId,
    ) -> Option<(f64, NodeId)> {
        let quantities = self.quantities(source_node_id, role_node_id);
        let reference_unit = quantities.first()?.1;
        let (value_sum, count_sum) = quantities
            .iter()
            .filter(|(_value, unit, _cmp, _count)| *unit == reference_unit)
            .fold((0.0, 0.0), |(value_sum, count_sum), (value, _unit, _cmp, count)| {
                (value_sum + value * f64::from(*count), count_sum + f64::from(*count))
            });
        if count_sum == 0.0 {
            return None;
        }
        Some((value_sum / count_sum, reference_unit))
    }

    // ════ pas 3 : les traits de surface, par langue (D4) ════

    /// lang — À quoi ça sert : obtenir, ou créer, l'index d'une langue, pour les appels qui prennent un `LangId` (`add_trait`).
    /// Exemple : dans une base `new("fr", FAMILIES)`, `lang("fr")` rend 1 et `lang("en")`, la première fois, 2 (la table 0 est le
    /// vocabulaire, D55).
    /// Ce qu'elle fait : rend `self.symbols.lang_id_or_create(lang_name)`.
    pub fn lang(&mut self, lang_name: &str) -> LangId {
        self.symbols.lang_id_or_create(lang_name)
    }

    /// add_trait — À quoi ça sert : compter une observation d'un trait de surface (un petit entier choisi par Cortex : 3 = « nombre »)
    /// dans une catégorie (1 = pluriel), pour une notion, dans une langue.
    /// Exemple : `add_trait(56, 1, 3, 1)` dix fois, puis `add_trait(56, 1, 3, 0)` trois fois.
    /// Ce qu'elle fait : appelle `self.memory.add_trait(node_id, lang_id, trait_id, category)`.
    pub fn add_trait(&mut self, node_id: NodeId, lang_id: LangId, trait_id: u8, category: u8) {
        self.memory.add_trait(node_id, lang_id, trait_id, category)
    }

    /// traits — À quoi ça sert : l'histogramme des catégories d'un trait, pour Cortex.
    /// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})` ; un trait jamais observé rend rien.
    /// Ce qu'elle fait : rend `self.memory.traits(node_id, lang_id, trait_id)`.
    pub fn traits(&self, node_id: NodeId, lang_id: LangId, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
        self.memory.traits(node_id, lang_id, trait_id)
    }

    // ════ pas 4 : le timecode et la provenance, par composé (D28, D29) ════

    /// mark_seen — À quoi ça sert : Cortex note le jour de lecture d'un composé (un numéro de jour qu'il fournit, jamais une horloge).
    /// Exemple : `mark_seen(old, 1000)`.
    /// Ce qu'elle fait : appelle `self.memory.mark_seen(compound_node_id, day)`.
    pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
        self.memory.mark_seen(compound_node_id, day)
    }

    /// seen — À quoi ça sert : (premier jour, dernier jour) de lecture d'un composé, pour Cortex.
    /// Exemple : `seen(old)` rend `Some((1000, 1000))` ; un composé jamais marqué rend rien.
    /// Ce qu'elle fait : rend `self.memory.seen(compound_node_id)`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.memory.seen(compound_node_id)
    }

    /// weight_recent — À quoi ça sert : le compte d'un composé, décru avec le temps : compte × 2^(−jours écoulés / demi-vie).
    /// Exemple : `weight_recent(neg, 9100, 365)` rend environ 165 pour un composé lu 200 fois au jour 9000.
    /// Ce qu'elle fait : rend `self.memory.weight_recent(compound_node_id, now_day, half_life_days)`.
    pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
        self.memory.weight_recent(compound_node_id, now_day, half_life_days)
    }

    /// add_provenance — À quoi ça sert : rattacher un composé au document où Cortex l'a lu. Le document est une notion, résolue
    /// par `intern(chemin)` (D56) ; huit documents au plus par composé.
    /// Exemple : `add_provenance(old, intern("corpus/astro.txt")?)`.
    /// Ce qu'elle fait : appelle `self.memory.add_provenance(compound_node_id, doc_node_id)`.
    pub fn add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: NodeId) {
        self.memory.add_provenance(compound_node_id, doc_node_id)
    }

    /// provenance — À quoi ça sert : les documents d'un composé, par ids (l'affichage par `name` est à l'appelant).
    /// Exemple : `provenance(old)` rend les huit ids ; un composé sans document rend la tranche vide.
    /// Ce qu'elle fait : rend `self.memory.provenance(compound_node_id)`.
    pub fn provenance(&self, compound_node_id: NodeId) -> &[NodeId] {
        self.memory.provenance(compound_node_id)
    }

    // ════ pas 5 : la surface, par langue (D25) ════

    /// set_surface — À quoi ça sert : Cortex range la phrase d'origine d'un composé, dans la langue qu'il nomme. La première
    /// phrase est gardée, les suivantes sont ignorées.
    /// Exemple : `set_surface(e, "rust", "Rust is fast")` crée la langue « rust » si elle manque.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id_or_create(lang_name);` puis
    /// `self.memory.set_surface(compound_node_id, lang_id, text)`.
    pub fn set_surface(&mut self, compound_node_id: NodeId, lang_name: &str, text: &str) {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        self.memory.set_surface(compound_node_id, lang_id, text)
    }

    /// surface — À quoi ça sert : la phrase d'origine d'un composé, dans la langue nommée.
    /// Exemple : `surface(e, "rust")` rend « Rust is fast » ; `surface(e, "python")` rend rien (langue inconnue : rien n'est créé).
    /// Ce qu'elle fait : rend `self.memory.surface(compound_node_id, self.symbols.lang_id(lang_name)?)`.
    pub fn surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str> {
        self.memory.surface(compound_node_id, self.symbols.lang_id(lang_name)?)
    }
    // ════ étape 5 : la table des motifs (D24), les arêtes dérivées, la confiance ════

    /// set_motif — À quoi ça sert : poser la confiance d'un motif (une suite de rôles) depuis Cortex, pour une tête ou pour toutes.
    /// Exemple : `set_motif(&[SIMILAIRE, agent], None, 0.8)` ; avec une tête, `set_motif(&[SIMILAIRE, agent], Some(manger), 0.5)` ;
    /// `set_motif(…, 1.0)` retire l'entrée (1,0 est le défaut, jamais stocké).
    /// Ce qu'elle fait : appelle `self.memory.set_motif(role_node_ids.to_vec(), head_node_id, confidence)`.
    pub fn set_motif(&mut self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>, confidence: f32) {
        self.memory.set_motif(role_node_ids.to_vec(), head_node_id, confidence)
    }

    /// motifs — À quoi ça sert : la table des motifs, triée, pour Cortex et pour `to_text`.
    /// Exemple : `[([8, 58], None, 0.8), ([3, 1], Some(manger), 0.9)]` est rendu trié par la liste des rôles : `[3, 1]` d'abord.
    /// Ce qu'elle fait : prend `self.memory.motifs()`, la trie par la liste des rôles (`sort_by` sur `.0`), la rend.
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        let mut motifs = self.memory.motifs();
        motifs.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        motifs
    }

    /// link_derived — À quoi ça sert : écrire à la main une arête de la famille dérivée (ce que la nuit fera à l'étape 8) : « chat ≈
    /// renard à 0,82 », ou « ce composé nié est une exception à ce schéma » (des composés : des ids comme les autres).
    /// Exemple : `link_derived(renard, SIMILAIRE, chat, 0.82)` ; `derived(renard, SIMILAIRE)` rend ensuite `[(chat, 0.82)]`.
    /// Ce qu'elle fait : 1. `let derived_family = self.families().derived;` ; 2. `self.memory.link(source_node_id, derived_family,
    /// role_node_id, target_node_id, (confidence * 1000.0) as Count)?` — le compte stocké est la confiance fois 1000, tronquée ;
    /// 3. rend `Ok(())`.
    pub fn link_derived(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        confidence: f32,
    ) -> Result<(), TakalayaError> {
        let derived_family = self.families().derived;
        self.memory
            .link(source_node_id, derived_family, role_node_id, target_node_id, (confidence * 1000.0) as Count)?;
        Ok(())
    }

    /// derived — À quoi ça sert : les arêtes dérivées d'un rôle, avec leur confiance en flottant.
    /// Exemple : `derived(renard, SIMILAIRE)` rend `[(chat, 0.82)]`.
    /// Ce qu'elle fait : prend `self.memory.links(source_node_id, self.families().derived, role_node_id)` ; divise chaque compte par
    /// 1000 ; trie par confiance décroissante (`total_cmp`), puis par id ; rend la liste.
    pub fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut derived: Vec<(NodeId, f32)> = self
            .memory
            .links(source_node_id, self.families().derived, role_node_id)
            .into_iter()
            .map(|(target_node_id, count)| (target_node_id, count as f32 / 1000.0))
            .collect();
        derived.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        derived
    }

    /// confidence — À quoi ça sert : la confiance d'un schéma (un nœud dérivé), pour Cortex.
    /// Exemple : `confidence(schéma)` rend `Some(0.92)` après la nuit (étape 8) ; sur une notion lue, rien.
    /// Ce qu'elle fait : rend `self.memory.confidence(node_id)`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.memory.confidence(node_id)
    }

    // ════ étape 7 : les langues (dont le son) — seule la résolution voit la langue (D56) ════

    /// intern_in — À quoi ça sert : interner une chaîne dans une langue donnée : le tampon `notion_in`, langue choisie. Une étiquette
    /// neuve fait une notion neuve : « cat » n'est pas « chat » tant que rien ne les a liés.
    /// Exemple : `intern_in("en", "cat")` rend 57, différent de 56 ; le même appel rend 57 encore.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id_or_create(lang_name);` puis rend `self.notion_in(lang_id, text)`.
    pub fn intern_in(&mut self, lang_name: &str, text: &str) -> Result<NodeId, TakalayaError> {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        self.notion_in(lang_id, text)
    }

    /// name_in — À quoi ça sert : le nom d'une notion dans une langue.
    /// Exemple : `name_in(56, "en")` rend rien avant le `denote`, « cat » après ; `name_in(56, "ja")` rend rien, sans créer « ja ».
    /// Ce qu'elle fait : rend `self.symbols.name_in(node_id, self.symbols.lang_id(lang_name)?)` : la langue est traduite sans
    /// création ; une langue inconnue rend rien.
    pub fn name_in(&self, node_id: NodeId, lang_name: &str) -> Option<&str> {
        self.symbols.name_in(node_id, self.symbols.lang_id(lang_name)?)
    }

    /// candidates — À quoi ça sert : « à quoi renvoie cette chaîne dans cette langue ? » (roadmap 02, §1.2), pour que Cortex
    /// désambiguïse.
    /// Exemple : après le `denote`, `candidates("en", "cat")` rend `[(56, 10), (57, 1)]` ; `candidates("ja", "x")` rend `[]`, sans
    /// créer la langue « ja ».
    /// Ce qu'elle fait : si `self.symbols.lang_id(lang_name)` trouve la langue, rend `self.symbols.candidates(lang_id, text)` ;
    /// sinon la tranche vide `&[]`.
    pub fn candidates(&self, lang_name: &str, text: &str) -> &[(NodeId, Count)] {
        match self.symbols.lang_id(lang_name) {
            Some(lang_id) => self.symbols.candidates(lang_id, text),
            None => &[],
        }
    }

    /// label_in — À quoi ça sert : l'étiquette d'un texte dans une langue, créée si elle manque (en internant le texte, ce qui crée
    /// aussi une notion pour elle : c'est accepté). Le pas commun de `denote` et `add_form`.
    /// Exemple : `label_in(2, "cat")` rend l'étiquette de « cat » en anglais, qu'elle existe déjà ou non.
    /// Ce qu'elle fait : `self.symbols.label_of(lang_id, text)` ; si rien, `self.notion_in(lang_id, text)?` puis `label_of` encore
    /// (qui existe alors forcément).
    fn label_in(&mut self, lang_id: LangId, text: &str) -> Result<LabelId, TakalayaError> {
        if let Some(label_id) = self.symbols.label_of(lang_id, text) {
            return Ok(label_id);
        }
        self.notion_in(lang_id, text)?;
        Ok(self.symbols.label_of(lang_id, text).expect("l'étiquette vient d'être créée par notion_in"))
    }

    /// denote — À quoi ça sert : « dans cette langue, cette chaîne désigne aussi cette notion » : l'écriture de l'alignement (une
    /// traduction, un dictionnaire, la nuit). Après elle, « cat » et « chat » sont la même notion 56 vue depuis deux langues ;
    /// 57 reste, moins comptée.
    /// Exemple : `denote("en", "cat", 56, 10)` : `candidates("en", "cat")` passe de `[(57, 1)]` à `[(56, 10), (57, 1)]`, et
    /// `name_in(56, "en")` rend « cat ».
    /// Ce qu'elle fait : 1. `let lang_id = self.symbols.lang_id_or_create(lang_name);` ; 2. l'étiquette par `label_in` ;
    ///    3. appelle `self.symbols.denote(lang_id, label_id, node_id, count)` ; 4. rend `Ok(())`.
    pub fn denote(&mut self, lang_name: &str, text: &str, node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        let label_id = self.label_in(lang_id, text)?;
        self.symbols.denote(lang_id, label_id, node_id, count);
        Ok(())
    }

    /// to_text_in — À quoi ça sert : le texte de la base dans une langue ; une notion qui n'y a pas de nom est marquée
    /// `[sans nom en L]` (SPEC 3.6.6).
    /// Exemple : `to_text_in("en")` rend « cat\n[sans nom en en]\n » si 56 a son nom anglais et 58 n'en a pas ; `to_text_in("ja")`
    /// rend une chaîne vide.
    /// Ce qu'elle fait : 1. traduit la langue par `self.symbols.lang_id` (chaîne vide si elle est inconnue) ; 2. prend les ids des
    ///    notions nommées (`notions()`), sans les réservés (id au-delà de `RESERVED_COUNT`), triés ; 3. pour chacune, une ligne : son
    ///    nom dans cette langue, ou `[sans nom en {lang_name}]`, suivi d'un saut de ligne ; rend le tout.
    pub fn to_text_in(&self, lang_name: &str) -> String {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return String::new();
        };
        let mut node_ids: Vec<NodeId> = self.symbols.notions().map(|(node_id, _)| node_id).filter(|&node_id| node_id > RESERVED_COUNT).collect();
        node_ids.sort_unstable();
        let mut text = String::new();
        for node_id in node_ids {
            match self.symbols.name_in(node_id, lang_id) {
                Some(name) => text.push_str(name),
                None => text.push_str(&format!("[sans nom en {lang_name}]")),
            }
            text.push('\n');
        }
        text
    }

    /// nearest — À quoi ça sert : les mots proches d'un mot inconnu, pour Cortex, qui choisit.
    /// Exemple : `nearest("fr", "chattes", 2)` rend `[("chatte", 1), ("chats", 2)]` ; `nearest("ja", "x", 2)` rend `[]`.
    /// Ce qu'elle fait : 1. traduit la langue par `self.symbols.lang_id` (liste vide si elle est inconnue : `let … else`) ;
    /// 2. prend `self.symbols.nearest(lang_id, text, max_distance)` ; 3. traduit chaque numéro d'étiquette en texte par
    /// `self.symbols.label_text(lang_id, label_id)` et rend les paires (texte, distance).
    pub fn nearest(&self, lang_name: &str, text: &str, max_distance: usize) -> Vec<(&str, usize)> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return Vec::new();
        };
        self.symbols
            .nearest(lang_id, text, max_distance)
            .into_iter()
            .map(|(label_id, distance)| (self.symbols.label_text(lang_id, label_id), distance))
            .collect()
    }

    /// add_form — À quoi ça sert : enregistrer une forme fléchie depuis Cortex, avec le lemme en texte.
    /// Exemple : `add_form("fr", "chats", "chat", &[(1, 1)])` ; si « chat » n'existait pas encore en fr, il est interné.
    /// Ce qu'elle fait : 1. `let lang_id = self.symbols.lang_id_or_create(lang_name);` ; 2. l'étiquette du lemme par `label_in` ;
    ///    3. `self.symbols.add_form(lang_id, text, lemma_label_id, traits.to_vec())` ; 4. rend `Ok(())`.
    pub fn add_form(&mut self, lang_name: &str, text: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Result<(), TakalayaError> {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        let lemma_label_id = self.label_in(lang_id, lemma_text)?;
        self.symbols.add_form(lang_id, text, lemma_label_id, traits.to_vec());
        Ok(())
    }

    /// lemma_of — À quoi ça sert : les analyses d'une forme, avec le lemme en texte.
    /// Exemple : `lemma_of("fr", "chats")` rend `[("chat", vec![(1, 1)])]` ; `lemma_of("fr", "court")` rend deux analyses ;
    /// `lemma_of("ja", "x")` rend `[]`.
    /// Ce qu'elle fait : traduit la langue par `self.symbols.lang_id` (liste vide si inconnue) ; pour chaque `Form` de
    /// `self.symbols.lemma_of(lang_id, text)`, rend (le texte du lemme par `label_text`, les traits copiés par `clone`).
    pub fn lemma_of(&self, lang_name: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return Vec::new();
        };
        self.symbols
            .lemma_of(lang_id, text)
            .into_iter()
            .map(|form| (self.symbols.label_text(lang_id, form.lemma_label_id), form.traits.clone()))
            .collect()
    }

    /// form_of — À quoi ça sert : la génération, depuis Cortex : « chat » au pluriel.
    /// Exemple : `form_of("fr", "chat", &[(1, 1)])` rend `Some("chats")`.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id(lang_name)?;` puis rend `self.symbols.form_of(lang_id,
    /// self.symbols.label_of(lang_id, lemma_text)?, traits)`.
    pub fn form_of(&self, lang_name: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Option<&str> {
        let lang_id = self.symbols.lang_id(lang_name)?;
        self.symbols.form_of(lang_id, self.symbols.label_of(lang_id, lemma_text)?, traits)
    }

    /// sounds_like — À quoi ça sert : les mots qui se prononcent comme celui-ci. Le son est une langue, « phon » : les homophones
    /// sont une étiquette `phon` qui dénote plusieurs notions ; rien n'est ajouté à `Memory`.
    /// Exemple : après `denote("phon", "/vɛʁ/", ver, 3)`, puis verre (5) et vert (4), `sounds_like(ver)` rend `[verre, vert]` (triés
    /// par id) ; un mot sans étiquette `phon` rend `[]`.
    /// Ce qu'elle fait : 1. le numéro de la langue « phon » par `self.symbols.lang_id("phon")` (liste vide si elle n'existe pas) ;
    /// 2. pour chaque (langue, étiquette) de `self.symbols.labels_of(node_id)` dont la langue est « phon » : chaque notion de
    ///    `self.symbols.denotes_of(langue, étiquette)`, sauf `node_id` lui-même, GARDÉE SEULEMENT si elle a un nom dans la langue des
    ///    textes (`self.symbols.name_in(notion, self.lang)` rend quelque chose) ; 3. trie par id, retire les doublons (`dedup`), rend.
    /// PIÈGE (D55) : la notion que `denote` crée pour l'étiquette « /vɛʁ/ » elle-même n'a d'étiquette qu'en « phon » ; sans le
    /// filtre du point 2, elle entrerait dans la liste.
    pub fn sounds_like(&self, node_id: NodeId) -> Vec<NodeId> {
        let Some(phon_lang_id) = self.symbols.lang_id("phon") else {
            return Vec::new();
        };
        let mut homophones: Vec<NodeId> = self
            .symbols
            .labels_of(node_id)
            .iter()
            .filter(|&&(lang_id, _)| lang_id == phon_lang_id)
            .flat_map(|&(lang_id, label_id)| self.symbols.denotes_of(lang_id, label_id).iter().map(|&(denoted_node_id, _)| denoted_node_id))
            .filter(|&denoted_node_id| denoted_node_id != node_id && self.symbols.name_in(denoted_node_id, self.lang).is_some())
            .collect();
        homophones.sort_unstable();
        homophones.dedup();
        homophones
    }

    // ════ étape 8 : la base pour une vue, le compteur partagé, les alias du jour, la nuit ════

    /// into_memory — À quoi ça sert : rendre la base pour une vue, dans les tests : `View::new(Arc::new(t.into_memory()))`. Consomme
    /// la façade (`self`, pas `&self`) : la base ne peut plus être écrite par elle.
    /// Exemple : `let base = Arc::new(t.into_memory());` puis `View::new(base.clone())`.
    /// Ce qu'elle fait : rend `self.memory`.
    pub fn into_memory(self) -> Memory {
        self.memory
    }

    /// ids_clone — À quoi ça sert : un compteur d'ids qui continue au même point, pour `View::compound` et `night::schemas` (ils
    /// créent des composés hors de la façade).
    /// Exemple : si `allocated()` vaut 90, `ids_clone().next()` rend 90.
    /// Ce qu'elle fait : rend `IdSpace::starting_at(self.ids.allocated())`.
    pub fn ids_clone(&self) -> IdSpace {
        IdSpace::starting_at(self.ids.allocated())
    }

    /// resolve — À quoi ça sert : le jour, avant la fusion physique, une lecture demande « quel est le vrai id de celui-ci ? ».
    /// Exemple : `resolve(voiture)` rend auto après `compute_aliases` ; `resolve(chat)` rend chat.
    /// Ce qu'elle fait : suit la table `alias` de la façade (celle du jour) jusqu'au survivant, avec une garde à 64 pas.
    pub fn resolve(&self, node_id: NodeId) -> NodeId {
        let mut current_node_id = node_id;
        let mut guard = 0;
        while let Some(&next_node_id) = self.alias.get(&current_node_id) {
            current_node_id = next_node_id;
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        current_node_id
    }

    /// compute_aliases — À quoi ça sert : calculer la table et la garder pour la journée (la fusion attend la nuit) ; seule la
    /// façade voit les étiquettes, donc c'est elle qui exige la même langue.
    /// Exemple : `auto` et `voiture` à 12 voisins identiques : `compute_aliases(0.9)` rend 1, et `resolve(voiture)` rend auto.
    /// Ce qu'elle fait : 1. une fermeture `allowed(a, b)` vraie si `self.symbols.lang_of(a)` existe et vaut `lang_of(b)` ;
    /// 2. `night::alias(&self.memory, threshold, true, &allowed)` ; 3. verse le résultat dans `self.alias` (`extend`) ; 4. rend le
    /// nombre d'alias trouvés.
    pub fn compute_aliases(&mut self, threshold: f32) -> usize {
        let symbols = &self.symbols;
        let allowed = |first_node_id: NodeId, second_node_id: NodeId| -> bool {
            symbols.lang_of(first_node_id).is_some() && symbols.lang_of(first_node_id) == symbols.lang_of(second_node_id)
        };
        let aliases = night::alias(&self.memory, threshold, true, &allowed);
        let alias_count = aliases.len();
        self.alias.extend(aliases);
        alias_count
    }

    /// apply_layer — À quoi ça sert : verser un calque dérivé dans la base — la nuit écrit des calques comme le jour, puis les
    /// consolide.
    /// Exemple : le calque des similaires (50 ≈ par notion) est versé : `derived(chat, SIMILAIRE)` lu sur la base les contient.
    /// Ce qu'elle fait (D94) : rien pour un calque vide ; sinon `layer::consolidate_in_place(&mut self.memory, &[layer::freeze(layer)])`,
    /// le calque versé dans la base elle-même (le même contenu que `consolidate_into_base` dans une copie ; la table d'alias rendue est
    /// ignorée : un calque dérivé ne crée pas de composé en double), puis les règles oubliées.
    fn apply_layer(&mut self, layer: layer::Layer) {
        if layer.is_empty() {
            return; // D94 : un calque vide (une base sans schéma, sans exception) ne change rien ; le verser recopiait toute la base
        }
        layer::consolidate_in_place(&mut self.memory, &[layer::freeze(layer)])
            .expect("un calque dérivé se consolide toujours : ses nœuds existent");
        self.forget_rules();
    }

    /// night — À quoi ça sert : la nuit entière, dans l'ordre, et son rapport (`NightReport`).
    /// Exemple (T8.16) : sur la base des oiseaux et du pingouin, `night()` rend un rapport où `schemas ≥ 1` et `exceptions ≥ 1`.
    /// Ce qu'elle fait, dans l'ordre : un rapport vide. Si la table d'alias du jour est vide, la calcule au seuil 0,9. S'il y a des
    /// alias : `merge_aliases` sur la base, la base remplacée par le résultat, `Symbols::redirect` avec la table étendue aux
    /// composés, le nombre d'alias dans le rapport, la table du jour vidée. Puis `global_pmi_update`. Puis le calque des similaires
    /// (50 par notion, sur les PMI) ; le nombre d'arêtes de ses `adds` dans le rapport (`edge_count` compte les sortantes : pas de
    /// division par deux) ; versé dans la base. Puis les schémas (support minimal 3, seuil de PMI 1,0) : leur nombre dans le
    /// rapport. Puis les exceptions (couverture minimale 0,5), calculées avant de verser les schémas (elles lisent le calque des
    /// schémas) ; leur nombre dans le rapport ; puis les deux calques versés. Enfin les motifs sur 1 000 composés : chaque (motif,
    /// tête) qui a eu au moins une tentative est posé dans la table des motifs avec sa confiance, et compté dans le rapport. Enfin
    /// (étape 11, D72) les comptes par sous-arbre des calques racines (`compute_subtree_counts`).
    pub fn night(&mut self) -> NightReport {
        const ALIAS_THRESHOLD: f32 = 0.9;
        const SIMILAR_TOP: usize = 50;
        const SCHEMA_SUPPORT_MIN: usize = 3;
        const PMI_MIN: f32 = 1.0;
        const EXCEPTION_COVERAGE_MIN: f32 = 0.5;
        const MOTIF_SAMPLE: usize = 1000;
        let mut report = NightReport::default();
        if self.alias.is_empty() {
            self.compute_aliases(ALIAS_THRESHOLD);
        }
        if !self.alias.is_empty() {
            let (merged_memory, compound_alias) =
                night::merge_aliases(&self.memory, &self.alias).expect("la fusion rejoue des arêtes existantes");
            self.memory = merged_memory;
            self.forget_rules();
            self.name_cache.clear(); // D129 : un id gardé peut désigner un nœud fusionné
            self.symbols.redirect(&compound_alias);
            report.aliases = self.alias.len();
            self.alias.clear();
        }
        self.memory.global_pmi_update();
        let similar_layer = night::similaires(&self.memory, SIMILAR_TOP, true);
        report.similar_edges = similar_layer.adds.edge_count();
        self.apply_layer(similar_layer);
        let (schema_layer, schema_stats) = night::schemas(&self.memory, &self.ids, SCHEMA_SUPPORT_MIN, PMI_MIN);
        report.schemas = schema_stats.len();
        let exception_layer = night::exceptions(&self.memory, &schema_layer, &schema_stats, EXCEPTION_COVERAGE_MIN, PMI_MIN);
        report.exceptions = exception_layer.adds.edge_count();
        self.apply_layer(schema_layer);
        self.apply_layer(exception_layer);
        for ((role_node_ids, head_node_id), confidence, attempts) in night::motifs(&self.memory, MOTIF_SAMPLE) {
            if attempts > 0 {
                self.memory.set_motif(role_node_ids, Some(head_node_id), confidence);
                report.motifs += 1;
            }
        }
        report.subtree_counts = self.compute_subtree_counts();
        report
    }

    // ════ étape 10, pas 1 : le PMI vivant (D38, D38.5) ════

    /// enable_live_pmi — À quoi ça sert : allumer le PMI vivant depuis Cortex : désormais chaque écriture dans la famille comptée
    /// pose le PMI de l'arête écrite, depuis les marges à jour et le `z_alpha` entretenu — trois logarithmes, pas de passe globale.
    /// Exemple : `t.sleep(); t.enable_live_pmi();` puis chaque `accumulate` tient son PMI à jour ; les arêtes écrites AVANT que les
    /// marges bougent gardent un PMI périmé jusqu'au prochain `sleep` (la dérive bornée de D38.5).
    /// Ce qu'elle fait : appelle `self.memory.enable_live_pmi()`.
    pub fn enable_live_pmi(&mut self) {
        self.memory.enable_live_pmi()
    }

    /// z_alpha — À quoi ça sert : vérifier l'entretien par différence : la valeur entretenue et la valeur recomptée, côte à côte.
    /// Exemple (T10.8) : après 200 liens et deux `replace`, `z_alpha()` rend deux nombres égaux à 1e-6 près.
    /// Ce qu'elle fait : rend `(self.memory.z_alpha(), self.memory.z_alpha_recount())`.
    pub fn z_alpha(&self) -> (f64, f64) {
        (self.memory.z_alpha(), self.memory.z_alpha_recount())
    }

    // ════ étape 10, pas 2 : les familles LIBRES (D58) — celles que la base ne déclare pas ; rangées sans être interprétées ════

    /// check_free_family — À quoi ça sert : le refus commun des deux écritures libres : une famille déclarée s'écrit par sa
    /// fonction, qui porte sa règle (écrire la structure par cette porte casserait l'empreinte d'un composé ; écrire la famille
    /// comptée contournerait `check_value`).
    /// Exemple : avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }`, `check_free_family(4)` rend `Ok(())` ;
    /// `check_free_family(1)` rend `Err(DeclaredFamily(1))`.
    /// Ce qu'elle fait : si `self.families().declares(family)`, rend `Err(TakalayaError::DeclaredFamily(family))` ; sinon `Ok(())`.
    fn check_free_family(&self, family: u8) -> Result<(), TakalayaError> {
        if self.families().declares(family) {
            return Err(TakalayaError::DeclaredFamily(family));
        }
        Ok(())
    }

    /// accumulate_in_family — À quoi ça sert : `source →rôle→ cible`, +count, dans une famille libre. Ni marge, ni PMI, ni règle de
    /// valeur : le sens est celui que Cortex a choisi (« ce document cite ce mot », famille 4).
    /// Exemple : `accumulate_in_family(rapport_2026, 4, cite, army, 2)` puis `(…, 1)` : `weight_in_family(rapport_2026, 4, cite, army)`
    /// vaut 3 ; `z_alpha()` et `global_links_count()` n'ont pas bougé ; `accumulate_in_family(rapport_2026, 1, cite, army, 1)` rend
    /// `Err(DeclaredFamily(1))`.
    /// Ce qu'elle fait : 1. `self.check_free_family(family)?` ; 2. `self.memory.link(…)?` ; 3. rend `Ok(())`.
    pub fn accumulate_in_family(
        &mut self,
        source_node_id: NodeId,
        family: u8,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), TakalayaError> {
        self.check_free_family(family)?;
        self.memory.link(source_node_id, family, role_node_id, target_node_id, count)?;
        Ok(())
    }

    /// replace_in_family — À quoi ça sert : poser un compte exact dans une famille libre (une correction).
    /// Exemple : après la valeur 3 ci-dessus, `replace_in_family(rapport_2026, 4, cite, army, 1)` : `weight_in_family(…)` vaut 1.
    /// Ce qu'elle fait : comme `accumulate_in_family`, avec `self.memory.set` au lieu de `self.memory.link`.
    pub fn replace_in_family(
        &mut self,
        source_node_id: NodeId,
        family: u8,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), TakalayaError> {
        self.check_free_family(family)?;
        self.memory.set(source_node_id, family, role_node_id, target_node_id, count)?;
        Ok(())
    }

    /// weight_in_family — À quoi ça sert : le compte d'un lien dans une famille quelconque, libre ou déclarée (lire ne casse rien).
    /// Exemple : `weight_in_family(rapport_2026, 4, cite, army)` rend `Some(1)` ; `weight_in_family(army, 1, agent, build)` rend le même
    /// compte que `weight(army, agent, build)` dans une base dont la famille comptée est 1.
    /// Ce qu'elle fait : rend `self.memory.weight(source_node_id, family, role_node_id, target_node_id)`.
    pub fn weight_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory.weight(source_node_id, family, role_node_id, target_node_id)
    }

    /// links_in_family — À quoi ça sert : les cibles d'un rôle dans une famille quelconque, les plus fortes d'abord (D19).
    /// Exemple : `links_in_family(rapport_2026, 4, cite)` rend `[(army, 1)]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links(source_node_id, family, role_node_id))`.
    pub fn links_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory.links(source_node_id, family, role_node_id))
    }

    /// sources_in_family — À quoi ça sert : le sens inverse : qui pointe vers cette cible par ce rôle, dans cette famille. C'est la
    /// lecture du miroir, gratuite.
    /// Exemple : `sources_in_family(army, 4, cite)` rend `[rapport_2026]` : les documents qui citent army.
    /// Ce qu'elle fait : prend `self.memory.sources(target_node_id, family, role_node_id)`, la trie par id, la rend.
    pub fn sources_in_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        let mut source_node_ids = self.memory.sources(target_node_id, family, role_node_id);
        source_node_ids.sort_unstable();
        source_node_ids
    }

    // ════ lectures inverses, tous rôles (phase 4 de Cortex : la couverture) ════

    /// sources_all — À quoi ça sert : qui pointe vers cette notion dans le profil, tous rôles confondus : le miroir de `links_all`.
    /// Exemple : `sources_all(eat)` rend `[(cat, 6), (mouse, 6)]`, triés par compte décroissant puis id (D19).
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.sources_all(target_node_id, self.families().stats))`.
    pub fn sources_all(&self, target_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory.sources_all(target_node_id, self.families().stats))
    }

    /// sources_all_top — À quoi ça sert (D95) : les `limit` premières de `sources_all`, sans trier le reste (`sources_all(n)[:200]` de
    /// Cortex sur un moyeu de 81 876 sources).
    /// Exemple : `sources_all_top(eat, 1)` rend `[(cat, 6)]`. Ce qu'elle fait : `self.memory.sources_all_top(cible, families.stats, limit)`.
    pub fn sources_all_top(&self, target_node_id: NodeId, limit: usize) -> Vec<(NodeId, Count)> {
        self.memory.sources_all_top(target_node_id, self.families().stats, limit)
    }

    /// occurrences_all — À quoi ça sert : les composés où cette notion est une partie, quel que soit le rôle (et ceux dont elle
    /// est la tête).
    /// Exemple : `occurrences_all(cat)` rend `[e]` pour `eat{agent: cat, patient: mouse}` ; `occurrences_all(eat)` rend `[e]` aussi.
    /// Ce qu'elle fait : les sources de la famille des structures qui pointent vers la notion, triées par id, sans doublon.
    pub fn occurrences_all(&self, node_id: NodeId) -> Vec<NodeId> {
        let mut compound_node_ids: Vec<NodeId> = self
            .memory
            .sources_all(node_id, self.families().structure)
            .into_iter()
            .map(|(compound_node_id, _)| compound_node_id)
            .collect();
        compound_node_ids.sort_unstable();
        compound_node_ids.dedup();
        compound_node_ids
    }

    /// exits — À quoi ça sert (D116) : toutes les sorties d'un nœud en un appel (ses liens comptés par rôle, ses événements par (tête,
    /// son rôle, le rôle d'une autre partie), avec leurs comptes) : ce que le pilote présente au réseau comme « ce qu'on peut suivre
    /// d'ici ». Exemple : voir `exits::exits_of`. Ce qu'elle fait : `exits_of` sur la base, avec `occurrences_all`.
    pub fn exits(&self, node_id: NodeId, limit: Option<usize>) -> exits::Exits {
        exits::exits_of(&self.memory, node_id, self.occurrences_all(node_id), limit)
    }

    /// part — À quoi ça sert : la partie d'un composé à un rôle, pour Cortex (le répondeur lit « l'agent de ce composé »).
    /// Exemple : `part(e, agent)` rend `Some(army)` pour `build{agent: army, patient: dam}` ; `part(e, lieu)` rend rien.
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, role_node_id)`.
    pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.memory.part(compound_node_id, role_node_id)
    }

    /// links_lmi — À quoi ça sert : les cibles d'une notion pondérées par l'information mutuelle locale (compte × PMI, la mesure
    /// du POC), tous rôles sommés : ce que la marche du POC suit, au lieu des comptes bruts qui favorisent « have » et « make ».
    /// Exemple : après `sleep()`, `links_lmi(water)` rend `[(oxygen, 41.2), (hydrogen, 38.0), …]` ; une arête au PMI nul pèse 0 et
    /// n'est pas rendue.
    /// Ce qu'elle fait : pour chaque arête de la famille comptée de la table sortante : `count × pmi` (le cache rempli par `sleep` ou
    /// le PMI vivant), sommé par cible ; garde les sommes positives ; trie par poids décroissant puis id.
    pub fn links_lmi(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut sums: FxHashMap<NodeId, f32> = FxHashMap::default();
        if let Some(adjacency) = self.memory.out(source_node_id) {
            for (key, edge) in adjacency.family(self.families().stats) {
                *sums.entry(key.node).or_insert(0.0) += edge.count as f32 * edge.pmi;
            }
        }
        let mut results: Vec<(NodeId, f32)> = sums.into_iter().filter(|&(_, lmi)| lmi > 0.0).collect();
        results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        results
    }

    /// links_pmi — À quoi ça sert : les cibles d'une notion avec leur PMI (l'information mutuelle, le cache rempli par `sleep`), tous
    /// rôles sommés : la matrice dont Cortex tire les plongements de notions (PLAN-INTELLECT §2.4).
    /// Exemple : après `sleep()`, `links_pmi(water)` rend `[(oxygen, 3.1), (dissolve, 2.4), …]` ; une arête au PMI nul n'est pas rendue.
    /// Ce qu'elle fait : pour chaque arête de la famille comptée de la table sortante, additionne le PMI par cible ; garde les sommes
    /// positives ; trie par PMI décroissant puis id.
    pub fn links_pmi(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut sums: FxHashMap<NodeId, f32> = FxHashMap::default();
        if let Some(adjacency) = self.memory.out(source_node_id) {
            for (key, edge) in adjacency.family(self.families().stats) {
                *sums.entry(key.node).or_insert(0.0) += edge.pmi;
            }
        }
        let mut results: Vec<(NodeId, f32)> = sums.into_iter().filter(|&(_, pmi)| pmi > 0.0).collect();
        results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        results
    }

}

/// sorted_by_count — À quoi ça sert : le tri D19, écrit une fois pour `links` et `links_all` — et pour l'archive (`archive.rs`, D60).
/// Fonction libre, après l'`impl`.
/// À compte égal, on départage par id et non par nom : le tri par nom est de la présentation, il appartient à l'appelant.
/// Exemple : `[(57, 2), (60, 5), (58, 2)]` rend `[(60, 5), (57, 2), (58, 2)]`.
/// Ce qu'elle fait : 1. `results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));` —
/// compte décroissant (`right` avant `left`), puis id croissant ; 2. rend `results`. Le paramètre est `mut` parce
/// qu'on trie le `Vec` reçu sur place.
pub(crate) fn sorted_by_count(mut results: Vec<(NodeId, Count)>) -> Vec<(NodeId, Count)> {
    results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    results
}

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

pub mod archive;
pub mod export;
pub mod ids;
pub mod layer;
pub mod memory;
pub mod night;
#[cfg(feature = "python")]
pub mod python;
pub mod reserved;
pub mod symbols;
pub mod walk;

use rkyv::{Archive, Deserialize, Serialize, from_bytes, to_bytes};
use std::fs::{read, write};
use std::path::Path;
use thiserror::Error;

use ids::IdSpace;
use rustc_hash::FxHashMap;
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

/// Les 55 noms réservés, dans l'ordre de leurs ids : le premier reçoit l'id 1, le dernier l'id 55.
/// Chaque constante de `reserved.rs` vaut la position de son nom ici (KIND = 1 ↔ "kind", AXE = 55 ↔ "axe").
pub const RESERVED: [&str; 55] = [
    // rôles 1..=20
    "kind",
    "assoc",
    "is_a",
    "est",
    "dénote",
    "de",
    "traduit",
    "≈",
    "instance",
    "exception",
    "polarité",
    "modalité",
    "temps",
    "aspect",
    "quant",
    "valeur",
    "cmp",
    "contexte",
    "tête",
    "attribut",
    // natures 21..=35
    "réservé",
    "notion",
    "composé",
    "événement",
    "groupe",
    "quantité",
    "nombre",
    "rôle",
    "individu",
    "schéma",
    "motif",
    "langue",
    "verbe",
    "nom",
    "unité",
    // valeurs de portée 36..=46 (étape 4)
    "non",
    "possible",
    "obligatoire",
    "souhaitable",
    "passé",
    "futur",
    "en_cours",
    "tous",
    "certains",
    "aucun",
    "la_plupart",
    // comparateurs 47..=52 (étape 4)
    "=",
    ">",
    "<",
    "~",
    ">=",
    "<=",
    // rôles de comparaison 53..=55
    "supérieur",
    "inférieur",
    "axe",
];

pub const QUALIFIERS: [NodeId; 5] = [ATTRIBUT, QUANT, VALEUR, CMP, CONTEXTE];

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
    #[error("absent du vocabulaire : {0}")]
    NotInVocabulary(String),
    #[error("valeur non numérique : {0}")]
    NotANumber(String),
    #[error("famille déclarée par la base, à écrire par sa fonction : {0}")]
    DeclaredFamily(u8),
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Takalaya {
    ids: IdSpace,
    pub(crate) symbols: Symbols,
    pub(crate) memory: Memory,
    /// La langue des textes (D55) : la table où une chaîne nue est cherchée. Fixée par `new`, sauvée avec la base.
    lang: LangId,
    /// Les alias du jour (étape 8, D49) : calculés par la nuit, appliqués par `resolve` aux lectures,
    /// fusionnés physiquement à la nuit suivante.
    alias: FxHashMap<NodeId, NodeId>,
}

/// Ce que la nuit rapporte (étape 8).
#[derive(Debug, Default)]
pub struct NightReport {
    pub aliases: usize,
    pub similar_edges: usize,
    pub schemas: usize,
    pub exceptions: usize,
    pub motifs: usize,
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
            }),
            lang,
            alias: FxHashMap::default(),
        };
        // les 55 réservés, ids 1..=55 dans l'ordre de RESERVED (pas notion_in : NOTION n'existe pas encore)
        for reserved_name in RESERVED {
            let node_id = takalaya.ids.next();
            takalaya.memory.touch(node_id);
            takalaya
                .symbols
                .bind(VOCABULARY, reserved_name, node_id)
                .unwrap();
        }
        // leurs natures, une fois les 55 créés : une arête exige que sa cible existe
        for node_id in 1..=RESERVED_COUNT {
            // `réservé` ne peut pas se déclarer lui-même : ce serait l'arête 21 → 21 (Reflexive)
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

    // ══ 1-bis. LES LANGUES : nommées par une chaîne, traduites en `LangId` (étape 7) ══════
    /// Un MOT d'une langue nommée → son id, créé s'il manque. Une étiquette neuve fait une notion neuve :
    /// « cat » n'est pas « chat » tant que rien ne les a liés.
    /// Exemple : `intern_in("en", "cat")` rend un id différent de celui de `intern("chat")`.
    /// Ce qu'elle fait : crée la langue si besoin (`lang_id_or_create`), puis rend `notion_in(lang_id, text)`.
    pub fn intern_in(&mut self, lang_name: &str, text: &str) -> Result<NodeId, TakalayaError> {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        self.notion_in(lang_id, text)
    }

    /// Le nom d'une notion dans une langue nommée.
    /// Exemple : `name_in(56, "en")` rend `None` avant le `denote`, `Some("cat")` après ; une langue inconnue
    /// rend `None` sans la créer.
    /// Ce qu'elle fait : traduit la langue par `lang_id` (sans création), puis `symbols.name_in`.
    pub fn name_in(&self, node_id: NodeId, lang_name: &str) -> Option<&str> {
        let lang_id = self.symbols.lang_id(lang_name)?;
        self.symbols.name_in(node_id, lang_id)
    }

    /// Les notions que cette chaîne désigne dans cette langue, par compte décroissant : la désambiguïtion.
    /// Exemple : après `denote("en", "cat", chat, 10)`, `candidates("en", "cat")[0].0` vaut `chat` ; une langue
    /// inconnue rend la tranche vide, sans rien créer.
    pub fn candidates(&self, lang_name: &str, text: &str) -> &[(NodeId, Count)] {
        match self.symbols.lang_id(lang_name) {
            Some(lang_id) => self.symbols.candidates(lang_id, text),
            None => &[],
        }
    }

    /// « Dans cette langue, cette chaîne désigne aussi cette notion » : l'écriture de l'alignement (une
    /// traduction, un dictionnaire, la nuit).
    /// Exemple : `denote("en", "cat", chat, 10)` fait de « cat » un nom anglais de la notion `chat`.
    /// Ce qu'elle fait : crée la langue si besoin ; retrouve l'étiquette par `label_of`, sinon la crée en internant
    /// le texte (`notion_in` crée aussi une notion pour elle : c'est accepté) ; puis `symbols.denote`.
    pub fn denote(
        &mut self,
        lang_name: &str,
        text: &str,
        node_id: NodeId,
        count: Count,
    ) -> Result<(), TakalayaError> {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        let label_id = match self.symbols.label_of(lang_id, text) {
            Some(label_id) => label_id,
            None => {
                self.notion_in(lang_id, text)?;
                self.symbols
                    .label_of(lang_id, text)
                    .ok_or(TakalayaError::Symbol(SymbolError::EmptyName))?
            }
        };
        self.symbols.denote(lang_id, label_id, node_id, count);
        Ok(())
    }

    /// Le texte de la base dans une langue nommée ; une notion qui n'y a pas de nom est marquée
    /// `[sans nom en {langue}]`.
    /// Exemple : `to_text_in("ja")` sur une base sans « ja » rend une chaîne vide.
    /// Ce qu'elle fait : traduit la langue (vide si inconnue) ; prend les notions nommées hors réservés, triées par
    /// id ; une ligne chacune : son nom dans la langue, ou le marqueur.
    pub fn to_text_in(&self, lang_name: &str) -> String {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return String::new();
        };
        let mut node_ids: Vec<NodeId> = self
            .symbols
            .notions()
            .map(|(node_id, _)| node_id)
            .filter(|node_id| *node_id > RESERVED_COUNT)
            .collect();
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

    /// Les mots proches d'un mot mal orthographié : la distance d'édition, dans la langue nommée.
    /// Exemple : `nearest("fr", "chattes", 2)` rend `[("chatte", 1), ("chats", 2)]` ; une langue inconnue, `[]`.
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

    /// Enregistrer une forme fléchie : `text` est une surface du lemme `lemma_text`, avec ses traits.
    /// Exemple : `add_form("fr", "chats", "chat", &[(0, 1)])`.
    pub fn add_form(
        &mut self,
        lang_name: &str,
        text: &str,
        lemma_text: &str,
        traits: &[(u8, u8)],
    ) -> Result<(), TakalayaError> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return Err(TakalayaError::Symbol(SymbolError::EmptyName));
        };
        let lemma_label_id = match self.symbols.label_of(lang_id, lemma_text) {
            Some(label_id) => label_id,
            None => {
                // un lemme jamais écrit se crée en l'internant, comme pour `denote`
                self.notion_in(lang_id, lemma_text)?;
                self.symbols
                    .label_of(lang_id, lemma_text)
                    .ok_or(TakalayaError::Symbol(SymbolError::EmptyName))?
            }
        };
        self.symbols.add_form(lang_id, text, lemma_label_id, traits);
        Ok(())
    }

    /// Les analyses d'une forme fléchie : le lemme, en texte, avec ses traits.
    /// Exemple : `lemma_of("fr", "chats")` rend `[("chat", vec![(0, 1)])]` ; « court » deux analyses ; une
    /// langue inconnue, `[]`.
    pub fn lemma_of(&self, lang_name: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)> {
        let Some(lang_id) = self.symbols.lang_id(lang_name) else {
            return Vec::new();
        };
        self.symbols
            .lemma_of(lang_id, text)
            .into_iter()
            .map(|form| {
                (
                    self.symbols.label_text(lang_id, form.lemma_label_id),
                    form.traits,
                )
            })
            .collect()
    }

    /// La surface d'un lemme avec ses traits exacts : la génération inverse (« chat » au pluriel).
    /// Exemple : `form_of("fr", "chat", &[(0, 1)])` rend `Some("chats")`.
    pub fn form_of(&self, lang_name: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Option<&str> {
        let lang_id = self.symbols.lang_id(lang_name)?;
        let lemma_label_id = self.symbols.label_of(lang_id, lemma_text)?;
        self.symbols.form_of(lang_id, lemma_label_id, traits)
    }

    /// Les homophones d'un nœud : les autres notions dénotées par ses étiquettes `phon`, qui ont un nom dans la
    /// langue des textes. Le son est une langue de plus dans `Symbols` (D55), jamais un nœud dans `Memory`.
    /// Exemple : après `denote("phon", "/vɛʁ/", ver, 3)` et `denote("phon", "/vɛʁ/", verre, 5)`,
    /// `sounds_like(ver)` contient `verre`.
    /// Ce qu'elle fait : langue « phon » si elle existe ; pour chaque étiquette `phon` du nœud, les notions
    /// dénotées sauf lui-même, gardées seulement si elles ont un nom dans la langue des textes ; trie par id,
    /// dédoublonne.
    pub fn sounds_like(&self, node_id: NodeId) -> Vec<NodeId> {
        let Some(phon_lang_id) = self.symbols.lang_id("phon") else {
            return Vec::new();
        };
        let mut found: Vec<NodeId> = Vec::new();
        for &(lang_id, label_id) in self.symbols.labels_of(node_id) {
            if lang_id != phon_lang_id {
                continue;
            }
            for &(denoted_node_id, _) in self.symbols.denotes_of(lang_id, label_id) {
                if denoted_node_id == node_id {
                    continue;
                }
                if self.symbols.name_in(denoted_node_id, self.lang).is_some() {
                    found.push(denoted_node_id);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// La valeur d'un rôle fermé (portée, comparateur) doit être un mot du vocabulaire (D55).
    fn check_value(
        &self,
        role_node_id: NodeId,
        value_node_id: NodeId,
    ) -> Result<(), TakalayaError> {
        if takes_vocabulary_value(role_node_id)
            && self.symbols.lang_of(value_node_id) != Some(VOCABULARY)
        {
            let value_text = self
                .name(value_node_id)
                .map(str::to_string)
                .unwrap_or_else(|| format!("#{value_node_id}"));
            return Err(TakalayaError::NotInVocabulary(value_text));
        }
        Ok(())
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
    /// Exemple : `declare(56, VERBE)` écrit (2, est, 33) dans la table sortante de build, et le miroir dans la table entrante
    /// de verbe. `declare(21, RESERVE)` est refusé par `MemoryError::Reflexive`.
    /// Ce qu'elle fait : lit la famille des natures avant l'emprunt mutable de `self.memory`, puis écrit l'arête de compte 1.
    fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError> {
        let nature_family = self.families().nature;
        self.memory
            .link(node_id, nature_family, EST, nature_node_id, 1)
    }

    // dans impl Takalaya
    /// À quoi ça sert : « ce nœud est-il un … ? », pour une notion (par son arête) comme pour un composé (par sa tête).
    ///
    /// Exemple : `has_nature(56, VERBE)` vrai (l'arête existe) ; `has_nature(61, EVENEMENT)` vrai : 61 n'a aucune arête de
    /// nature, mais sa tête 56 est un verbe ; `has_nature(61, COMPOSE)` vrai : 61 a une tête ; `has_nature(57, EVENEMENT)`
    /// faux : army n'a pas de tête ; `has_nature(61, ROLE)` faux : rôle ne se déduit pas.
    ///
    /// Ce qu'elle fait :
    ///   1. si `self.memory.has(node_id, self.families().nature, EST, nature_node_id)`, rend vrai ;
    ///   2. traduit la nature demandée en la nature que la tête doit avoir : EVENEMENT → VERBE, GROUPE → NOM,
    ///      QUANTITE → UNITE, COMPOSE → 0 (aucune condition) ; pour toute autre nature, rend faux ;
    ///   3. si `self.memory.head(node_id)` ne rend rien, rend faux ;
    ///   4. sinon, si la nature demandée est COMPOSE, rend vrai ; sinon rend `self.has_nature(tête, nature traduite)`
    ///      (récursif : une tête peut être elle-même un composé).
    ///
    /// Idiome : l'étape 2 est un `match nature_node_id { EVENEMENT => VERBE, GROUPE => NOM, QUANTITE => UNITE, COMPOSE => 0,
    /// _ => return false }` ; les constantes de `reserved.rs` sont des `const`, elles s'écrivent dans un motif.
    fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
        if self
            .memory
            .has(node_id, self.families().nature, EST, nature_node_id)
        {
            return true;
        }
        // la nature que la tête doit avoir ; 0 = aucune condition (composé : il suffit d'avoir une tête)
        let head_nature_node_id = match nature_node_id {
            EVENEMENT => VERBE,
            GROUPE => NOM,
            QUANTITE => UNITE,
            COMPOSE => 0,
            _ => return false,
        };
        let Some(head_node_id) = self.memory.head(node_id) else {
            return false;
        };
        nature_node_id == COMPOSE || self.has_nature(head_node_id, head_nature_node_id)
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

    // ════ écrire : par ids, le rôle toujours en argument ════

    /// accumulate — À quoi ça sert : ajouter `count` au lien `source →rôle→ cible` du profil. C'est la seule écriture du
    /// profil, et le rôle est toujours un argument.
    /// Exemple : `accumulate(56, 58, 57, 3)` puis `accumulate(56, 58, 57, 1)` : le compte de army →agent→ build vaut 4.
    /// `accumulate(56, POLARITE, nn, 1)`, avec « nn » un mot du texte, est refusé par `NotInVocabulary("nn")`.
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

    // ── étape 10 : les familles LIBRES (D58) — celles que la base ne déclare pas ; takalaya les range sans les interpréter
    /// Une famille déclarée s'écrit par sa fonction (`accumulate`, `event`, `declare`, la nuit) : par cette porte on
    /// contournerait sa règle (le compte d'un composé, la valeur d'un rôle fermé). La refuser protège la base.
    fn check_free_family(&self, family: u8) -> Result<(), TakalayaError> {
        if self.families().declares(family) {
            return Err(TakalayaError::DeclaredFamily(family));
        }
        Ok(())
    }
    /// `source →rôle→ cible`, +count, dans une famille LIBRE. Ni marge, ni PMI, ni règle de valeur : le sens est
    /// celui que le remplisseur a choisi.
    pub fn accumulate_in_family(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.check_free_family(family)?;
        self.memory.link(source_node_id, family, role_node_id, target_node_id, count)?;
        Ok(())
    }
    /// Le compte d'un lien d'une famille libre, remplacé.
    pub fn replace_in_family(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.check_free_family(family)?;
        self.memory.set(source_node_id, family, role_node_id, target_node_id, count)?;
        Ok(())
    }
    /// Étape 10 : le PMI vivant — chaque écriture du profil remplit `Edge.pmi` depuis les marges vivantes.
    pub fn enable_live_pmi(&mut self) {
        self.memory.enable_live_pmi();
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

    /// Étape 10 : le compte d'un lien dans une famille, déclarée ou libre — une lecture ne casse rien.
    pub fn weight_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory.weight(source_node_id, family, role_node_id, target_node_id)
    }
    /// Étape 10 : les cibles d'un rôle dans une famille, triées comme D19.
    pub fn links_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory.links(source_node_id, family, role_node_id))
    }
    /// Étape 10 : les sources qui pointent vers `target` par ce rôle dans cette famille, par id croissant (le miroir).
    pub fn sources_in_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        let mut results = self.memory.sources(target_node_id, family, role_node_id);
        results.sort();
        results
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
    /// La base, pour une vue (étape 8) : consomme la façade.
    pub fn into_memory(self) -> Memory {
        self.memory
    }
    /// L'allocateur partagé (étape 8) : une copie qui continue au même point — les composés des calques
    /// n'entrent pas en collision avec ceux de la base.
    pub fn ids_clone(&self) -> IdSpace {
        IdSpace::starting_at(self.ids.allocated())
    }

    /// (z_alpha entretenu par différence, z_alpha recompté) — pour vérifier l'entretien (T10.8).
    pub fn z_alpha(&self) -> (f64, f64) {
        (self.memory.z_alpha(), self.memory.z_alpha_recount())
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
    // ══ étape 8 : les alias du jour et la nuit ═══════════════════════════════════════════
    /// L'alias d'un nœud, résolu jusqu'au survivant (garde : 64 sauts).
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

    /// Les alias du jour : similarité ≥ seuil dans les deux sens, profils riches uniquement, même langue
    /// d'étiquettes exigée (la façade seule voit les langues). Rend leur nombre.
    pub fn compute_aliases(&mut self, threshold: f32) -> usize {
        let symbols = &self.symbols;
        let allowed = |first_node_id: NodeId, second_node_id: NodeId| -> bool {
            symbols.lang_of(first_node_id).is_some()
                && symbols.lang_of(first_node_id) == symbols.lang_of(second_node_id)
        };
        let aliases = night::alias(&self.memory, threshold, true, &allowed);
        let alias_count = aliases.len();
        self.alias.extend(aliases);
        alias_count
    }

    /// Verser un calque dérivé dans la base (la nuit écrit des calques, jamais la base directement).
    fn apply_layer(&mut self, layer: layer::Layer) {
        let (merged_memory, _) =
            layer::consolidate_into_base(&self.memory, &[layer::freeze(layer)]).expect("consolidation");
        self.memory = merged_memory;
    }

    /// La nuit, dans l'ordre : alias → pmi → similaires → schémas → exceptions → motifs.
    pub fn night(&mut self) -> NightReport {
        let mut report = NightReport::default();
        if self.alias.is_empty() {
            self.compute_aliases(0.9);
        }
        if !self.alias.is_empty() {
            let (merged_memory, compound_alias) =
                night::merge_aliases(&self.memory, &self.alias).expect("fusion");
            self.memory = merged_memory;
            self.symbols.redirect(&compound_alias);
            report.aliases = self.alias.len();
            self.alias.clear();
        }
        self.memory.global_pmi_update();
        let similar_layer = night::similaires(&self.memory, 50, true);
        report.similar_edges = similar_layer.adds.edge_count(); // les arêtes SORTANTES (pas les miroirs)
        self.apply_layer(similar_layer);
        let (schema_layer, schema_stats) = night::schemas(&self.memory, &self.ids, 3, 1.0);
        report.schemas = schema_stats.len();
        let exception_layer = night::exceptions(&self.memory, &schema_layer, &schema_stats, 0.5, 1.0);
        report.exceptions = exception_layer.adds.edge_count();
        self.apply_layer(schema_layer);
        self.apply_layer(exception_layer);
        for ((role_node_ids, head_node_id), confidence, attempts) in night::motifs(&self.memory, 1000) {
            if attempts > 0 {
                self.memory.set_motif(role_node_ids, Some(head_node_id), confidence);
                report.motifs += 1;
            }
        }
        report
    }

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
        // la table des motifs (étape 5) : une ligne par motif, les rôles nommés, la tête entre
        // crochets, puis la confiance — `≈ agent 0.8`, `is_a kind [manger] 0.9`
        let motifs = self.memory.motifs();
        if !motifs.is_empty() {
            text.push_str("motifs:\n");
            for (role_node_ids, head_node_id, confidence) in &motifs {
                let roles: Vec<String> = role_node_ids.iter().map(|&role_node_id| self.role_name(role_node_id).to_string()).collect();
                match head_node_id {
                    Some(head_node_id) => text.push_str(&format!("{} [{}] {}\n", roles.join(" "), self.render(*head_node_id), confidence)),
                    None => text.push_str(&format!("{} {}\n", roles.join(" "), confidence)),
                }
            }
        }
        text
    }

    pub fn save(&self, path: &Path) -> Result<(), TakalayaError> {
        let octets = to_bytes::<rkyv::rancor::Error>(self)
            .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
        write(path, &octets).map_err(|e| TakalayaError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Takalaya, TakalayaError> {
        let raw = read(path).map_err(|e| TakalayaError::Io(e.to_string()))?;

        let mut aligned = rkyv::util::AlignedVec::<16>::new();
        aligned.extend_from_slice(&raw);

        let snap = from_bytes::<Takalaya, rkyv::rancor::Error>(&aligned)
            .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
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
    /// et `allocated()` n'a pas bougé. `compound(56, &[(POLARITE, 57)], 1)` est refusé par `NotInVocabulary("army")` :
    /// la valeur d'une polarité doit être un mot du vocabulaire (pas 3.4.4).
    ///
    /// Ce qu'elle fait :
    ///   1. pour chaque (rôle, partie) : `self.check_value(rôle, partie)?` ;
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
        for part in parts {
            self.check_value(part.0, part.1)?;
        }
        let skeleton = Skeleton::canonical(&self.memory.layout(), head_node_id, parts);
        if let Some(id) = self.memory.find(&skeleton) {
            self.memory.bump(id, count)?;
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
        Ok((id, true))
    }

    /// À quoi ça sert : le corps commun de `event`, `group` et (étape 4) `quantity` : déclarer la nature de la tête, puis
    /// créer le composé avec un compte de 1.
    ///
    /// Exemple : `head_of_nature(56, VERBE, &[(59, 57), (60, 58)])` déclare build verbe (s'il ne l'était pas) et rend 61.
    /// `head_of_nature(999, VERBE, …)` est refusé par `NENode` : la tête n'existe pas.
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

    /// À quoi ça sert : écrire une phrase : un composé dont la tête est un verbe.
    ///
    /// Exemple : `event(56, &[(59, 57), (60, 58)])` rend 61 ; ensuite `is(56, VERBE)` et `is(61, EVENEMENT)` sont vrais.
    /// Une partie peut être un composé : « les scientifiques croient que [la Terre se réchauffe] » met l'id du composé
    /// intérieur en patient (étape 3).
    ///
    /// Ce qu'elle fait : rend `self.head_of_nature(verb_node_id, VERBE, parts)`.
    pub fn event(
        &mut self,
        verb_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Result<NodeId, TakalayaError> {
        self.head_of_nature(verb_node_id, VERBE, parts)
    }

    /// À quoi ça sert : écrire un groupe nominal : un composé dont la tête est un nom.
    ///
    /// Exemple : avec `united_states` = 62, `group(57, &[(ATTRIBUT, 62)])` rend 63 = `army{attribut: united_states}` ;
    /// ensuite `is(57, NOM)` et `is(63, GROUPE)` sont vrais, et 63 peut être agent d'un `event`.
    ///
    /// Ce qu'elle fait : rend `self.head_of_nature(noun_node_id, NOM, parts)`.
    pub fn group(
        &mut self,
        noun_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
    ) -> Result<NodeId, TakalayaError> {
        self.head_of_nature(noun_node_id, NOM, parts)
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
    /// Exemple : `matching(Some(56), &[(60, 58)], &[], &[])` rendra `[61, 64]` au pas 8 ; à ce pas, l'appeler arrête le test.
    /// Ce qu'elle fait, À CE PAS : rien (`todo!()`) ; son corps s'écrit au pas 8, §8.2.
    pub fn matching(
        &self,
        head_node_id: Option<NodeId>,
        parts: &[(NodeId, NodeId)],
        forbidden: &[(NodeId, NodeId)],
        natures: &[NodeId],
    ) -> Vec<NodeId> {
        let families = self.families();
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
        let mut results = self.memory.matching(&constraints, forbidden);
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
    /// participants. Par ids (D56) : l'affichage est à l'appelant, par `render`.
    /// Exemple : `detours(g)` rend `[(ATTRIBUT, blue)]` ; `detours(b)` rend `[]` (agent et patient sont des participants).
    /// Ce qu'elle fait : rend `self.memory.detours(compound_node_id, &QUALIFIERS)`.
    pub fn detours(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        self.memory.detours(compound_node_id, &QUALIFIERS)
    }

    /// is_negated — À quoi ça sert : « cette phrase dit-elle le contraire ? ». `fill` (étape 5) exclut les niés de la lecture
    /// et les compte comme des « non ».
    /// Exemple : `is_negated(e)` rend vrai ; sur `fly{agent: bird}`, faux.
    /// Ce qu'elle fait : rend `self.memory.has_part(compound_node_id, POLARITE, NON)`.
    pub fn is_negated(&self, compound_node_id: NodeId) -> bool {
        self.memory.has_part(compound_node_id, POLARITE, NON)
    }

    /// modality — À quoi ça sert : « possible, obligatoire, souhaitable, ou rien ».
    /// Exemple : `modality(e)` rend `Some(POSSIBLE)` (37) ; sur `fly{agent: bird}`, rien.
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, MODALITE)` (rien s'il n'y a pas de partie à ce rôle).
    pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.memory.part(compound_node_id, MODALITE)
    }

    /// tense — À quoi ça sert : le temps de la phrase : passé, futur, ou rien pour le présent.
    /// Exemple : `tense(e)` rend rien : le présent est l'absence de partie ; sur `fly{agent: bird, temps: passé}`, `Some(PASSE)` (40).
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, TEMPS)`.
    pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.memory.part(compound_node_id, TEMPS)
    }

    /// aspect — À quoi ça sert : l'aspect de la phrase : en cours, ou rien.
    /// Exemple : sur `warm{agent: earth, aspect: en_cours}`, `Some(EN_COURS)` (42) ; `aspect(e)` rend rien.
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, ASPECT)`.
    pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.memory.part(compound_node_id, ASPECT)
    }

    /// quantifier — À quoi ça sert : « tous, certains, aucun ». Il est porté par le groupe, pas par l'événement (D2).
    /// Exemple : `quantifier(g)` rend `Some(AUCUN)` (45) ; `quantifier(e)` rend rien : l'événement n'a pas de partie `quant`.
    /// Ce qu'elle fait : rend `self.memory.part(group_node_id, QUANT)`.
    pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId> {
        self.memory.part(group_node_id, QUANT)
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

    /// quantity — À quoi ça sert : « 20 kg », « plus d'une heure » : le composé `unité{valeur: n, cmp: c}`. Sa tête est l'unité,
    /// donc sa nature `quantité` se déduit (D52.3).
    /// Exemple : `quantity(kg, n20, None)` rend 72, `kg{valeur: 20}` ; le même appel rend 72 encore (hash-consing) ;
    /// `quantity(heure, n1, Some(SUP))` rend un autre id, `heure{valeur: 1, cmp: >}` ; `quantity(heure, n1, Some(un mot du
    /// texte))` est refusé par `NotInVocabulary` (02 §3.4.4).
    /// Ce qu'elle fait : 1. `let mut parts = vec![(VALEUR, number_node_id)];` ; 2. si un comparateur est donné, ajoute
    ///    `(CMP, comparateur)` ; 3. rend `self.head_of_nature(unit_node_id, UNITE, &parts)` (02 pas 7) : la tête est déclarée
    ///    `unité`, et `compound` vérifie le comparateur avant de créer.
    pub fn quantity(
        &mut self,
        unit_node_id: NodeId,
        number_node_id: NodeId,
        cmp_node_id_opt: Option<NodeId>,
    ) -> Result<NodeId, TakalayaError> {
        let mut parts = vec![(VALEUR, number_node_id)];
        if let Some(cmp_node_id) = cmp_node_id_opt {
            parts.push((CMP, cmp_node_id));
        }
        self.head_of_nature(unit_node_id, UNITE, &parts)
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
    /// Ce qu'elle fait : chaque cible du lien `lynx →weight→ …` est censée être une quantité, c'est-à-dire un composé
    /// `unité{valeur: nombre, cmp: comparateur}` posé par `quantity` : 72 = `kg{valeur: 71}` où 71 est la notion « 20 ».
    /// « Sa partie au rôle R » veut dire : le nœud rangé dans ce composé sous le rôle R, lu par `self.memory.part(composé, R)`
    /// (03 pas 1, la tranche (structure, R) de sa table sortante). Pour 72 : la partie au rôle `VALEUR` est 71, la partie au
    /// rôle `CMP` n'existe pas (`None`).
    /// Pour chaque (cible, compte) de `self.memory.links(source_node_id, self.families().stats, role_node_id)` :
    ///    1. l'unité est la tête de la cible, `self.memory.head(cible)` (kg pour 72) ;
    ///    2. la valeur est le nombre rangé sous le rôle `VALEUR`, relu dans la colonne des nombres :
    ///       `self.memory.numeric(self.memory.part(cible, VALEUR)?)?` (71 → 20.0) ;
    ///    3. si l'un des deux manque, la cible n'est pas une quantité (un `weight` vers une notion ordinaire) : on la saute.
    ///       Idiome : `filter_map(|(cible, compte)| { … ; Some((…)) })` — dans la fermeture, `?` rend `None`, et `filter_map`
    ///       écarte ce `None` ; dans une boucle `for`, `?` ne compile pas (la fonction rend un `Vec`), il faudrait
    ///       `let Some(unité) = … else { continue };` ;
    ///    4. le comparateur est `self.memory.part(cible, CMP)`, un `Option` gardé tel quel ;
    ///    5. rend (valeur, unité, comparateur, compte).
    pub fn quantities(
        &self,
        source_node_id: NodeId,
        role_node_id: NodeId,
    ) -> Vec<(f64, NodeId, Option<NodeId>, Count)> {
        self.memory
            .links(source_node_id, self.families().stats, role_node_id)
            .into_iter()
            .filter_map(|(node_id, count)| {
                let unit = self.memory.head(node_id)?;
                let value = self.memory.numeric(self.memory.part(node_id, VALEUR)?)?;
                let cmp = self.memory.part(node_id, CMP);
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
        let Some(&(_, reference_unit, _, _)) = quantities.first() else {
            return None;
        };
        let mut value_sum = 0.0;
        let mut count_sum = 0.0;
        for (value, unit, _cmp, count) in &quantities {
            if *unit != reference_unit {
                continue;
            }
            value_sum += value * f64::from(*count);
            count_sum += f64::from(*count);
        }
        if count_sum == 0.0 {
            return None;
        }
        Some((value_sum / count_sum, reference_unit))
    }

    /// lang — À quoi ça sert : la façade de langue, avancée depuis l'étape 7 (contrat T4.10).
    /// Résout le nom de langue avec Symbols::lang_id_or_create. Un nom inconnu crée
    /// une table une seule fois. Deux appels pour « fr » donnent le même LangId.
    pub fn lang(&mut self, lang_name: &str) -> LangId {
        self.symbols.lang_id_or_create(lang_name)
    }

    /// add_trait — À quoi ça sert : la même observation, depuis Cortex.
    /// Exemple : `add_trait(56, 1, 3, 1)` dix fois, puis `add_trait(56, 1, 3, 0)` trois fois.
    /// Ce qu'elle fait : appelle `self.memory.add_trait(node_id, lang_id, trait_id, category)`.
    pub fn add_trait(&mut self, node_id: NodeId, lang_id: LangId, trait_id: u8, category: u8) {
        self.memory.add_trait(node_id, lang_id, trait_id, category)
    }

    /// traits — À quoi ça sert : l'histogramme, pour Cortex.
    /// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})`.
    /// Ce qu'elle fait : rend `self.memory.traits(node_id, lang_id, trait_id)`.
    pub fn traits(&self, node_id: NodeId, lang_id: LangId, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
        self.memory.traits(node_id, lang_id, trait_id)
    }

    /// mark_seen — À quoi ça sert : Cortex note le jour où un composé a été lu.
    /// Exemple : `mark_seen(old, 1000)`.
    /// Ce qu'elle fait : appelle `self.memory.mark_seen(compound_node_id, day)`.
    pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
        self.memory.mark_seen(compound_node_id, day)
    }

    /// seen — À quoi ça sert : (premier jour, dernier jour), pour Cortex.
    /// Exemple : `seen(old)` rend `Some((1000, 1000))`.
    /// Ce qu'elle fait : rend `self.memory.seen(compound_node_id)`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.memory.seen(compound_node_id)
    }

    /// weight_recent — À quoi ça sert : le poids décrû avec le temps, pour Cortex.
    /// Exemple : `weight_recent(neg, 9100, 365)` rend environ 165.
    /// Ce qu'elle fait : rend `self.memory.weight_recent(compound_node_id, now_day, half_life_days)`.
    pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
        self.memory.weight_recent(compound_node_id, now_day, half_life_days)
    }

    /// add_provenance — À quoi ça sert : rattacher un composé au document où Cortex l'a lu.
    /// Exemple : `add_provenance(old, intern("corpus/astro.txt")?)`.
    /// Ce qu'elle fait : appelle `self.memory.add_provenance(compound_node_id, document_node_id)`.
    pub fn add_provenance(&mut self, compound_node_id: NodeId, document_node_id: NodeId) {
        self.memory.add_provenance(compound_node_id, document_node_id)
    }

    /// provenance — À quoi ça sert : les documents d'un composé, par ids (l'affichage par `name` appartient à l'appelant).
    /// Exemple : `provenance(old)` rend la tranche des huit au plus.
    /// Ce qu'elle fait : rend `self.memory.provenance(compound_node_id)`.
    pub fn provenance(&self, compound_node_id: NodeId) -> &[NodeId] {
        self.memory.provenance(compound_node_id)
    }

    /// set_surface — À quoi ça sert : Cortex range la phrase d'origine, dans la langue qu'il nomme.
    /// Exemple : `set_surface(e, "rust", "Rust is fast")` crée la langue « rust » si elle manque.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id_or_create(lang_name);` puis
    /// `self.memory.set_surface(compound_node_id, lang_id, text)`.
    pub fn set_surface(&mut self, compound_node_id: NodeId, lang_name: &str, text: &str) {
        let lang_id = self.symbols.lang_id_or_create(lang_name);
        self.memory.set_surface(compound_node_id, lang_id, text)
    }

    /// surface — À quoi ça sert : la phrase d'origine, dans la langue nommée.
    /// Exemple : `surface(e, "rust")` rend « Rust is fast » ; `surface(e, "python")` rend rien (langue inconnue : rien n'est créé).
    /// Ce qu'elle fait : rend `self.memory.surface(compound_node_id, self.symbols.lang_id(lang_name)?)`.
    pub fn surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str> {
        let lang_id = self.symbols.lang_id(lang_name)?;
        self.memory.surface(compound_node_id, lang_id)
    }

    /// set_motif — À quoi ça sert : poser la confiance d'un motif de rôles, pour une tête ou pour toutes.
    /// Exemple : `set_motif(&[SIMILAIRE, agent], None, 0.8)` ; `set_motif(&[8, 58], None, 1.0)` retire l'entrée.
    /// Ce qu'elle fait : appelle `self.memory.set_motif(role_node_ids.to_vec(), head_node_id, confidence)`.
    pub fn set_motif(&mut self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>, confidence: f32) {
        self.memory.set_motif(role_node_ids.to_vec(), head_node_id, confidence)
    }

    /// motifs — À quoi ça sert : relire la table des motifs, triée par rôles puis tête, pour Cortex.
    /// Exemple : `[(vec![3, KIND], None, 0.9)]`.
    /// Ce qu'elle fait : appelle `self.memory.motifs()`, la trie par rôles puis tête, la rend.
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        let mut motifs = self.memory.motifs();
        motifs.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        motifs
    }

    /// link_derived — À quoi ça sert : poser une arête de la famille dérivée avec sa confiance.
    /// Exemple : `link_derived(renard, SIMILAIRE, chat, 0.82)`.
    /// Ce qu'elle fait : stocke `confidence × 1000` comme compte dans la famille dérivée.
    pub fn link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, confidence: f32) -> Result<(), TakalayaError> {
        let derived_family = self.families().derived;
        self.memory
            .link(source_node_id, derived_family, role_node_id, target_node_id, (confidence * 1000.0) as Count)?;
        Ok(())
    }

    /// derived — À quoi ça sert : relire les arêtes dérivées d'un nœud, avec leur confiance.
    /// Exemple : `derived(renard, SIMILAIRE)` rend `[(chat, 0.82)]`.
    /// Ce qu'elle fait : divide chaque compte par 1000 et trie par confiance décroissante, puis par id.
    pub fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let derived_family = self.families().derived;
        let mut links: Vec<(NodeId, f32)> = self
            .memory
            .links(source_node_id, derived_family, role_node_id)
            .into_iter()
            .map(|(node_id, count)| (node_id, count as f32 / 1000.0))
            .collect();
        links.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
        links
    }

    /// confidence — À quoi ça sert : relire la confiance d'un nœud dérivé (étape 8).
    /// Exemple : `confidence(schéma)` rend `Some(0.92)`.
    /// Ce qu'elle fait : rend `self.memory.confidence(node_id)`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.memory.confidence(node_id)
    }
}

/// sorted_by_count — À quoi ça sert : le tri D19, écrit une fois pour `links` et `links_all`. Fonction libre, après l'`impl`.
/// À compte égal, on départage par id et non par nom : le tri par nom est de la présentation, il appartient à l'appelant.
/// Exemple : `[(57, 2), (60, 5), (58, 2)]` rend `[(60, 5), (57, 2), (58, 2)]`.
/// Ce qu'elle fait : 1. `results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));` —
/// compte décroissant (`right` avant `left`), puis id croissant ; 2. rend `results`. Le paramètre est `mut` parce
/// qu'on trie le `Vec` reçu sur place.
fn sorted_by_count(mut results: Vec<(NodeId, Count)>) -> Vec<(NodeId, Count)> {
    results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    results
}

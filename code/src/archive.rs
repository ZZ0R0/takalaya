//! L'échelle (étape 8, D17, D60) : la forme archivée de `Takalaya`, ouverte par mmap et lue EN PLACE. Rien n'est reconstruit : le
//! fichier est mappé en mémoire, rkyv lit les octets tels quels. 100 000 événements : `load` = 40 ms et 60 Mo de RAM ;
//! `ArchivedView::open` < 1 ms, la RAM est le cache du système.
//!
//! D60 : l'archive porte TOUTE la lecture de la façade (`ArchivedView`, les mêmes noms, les mêmes tris, les mêmes refus que
//! `Takalaya`), et PLUSIEURS archives se présentent comme une seule base en lecture (`Archives`) : c'est ainsi que Cortex interroge
//! Wikipédia anglais entier, ingéré en ~16 bases de 2 à 7 Go, sans en charger aucune.
//!
//! Les lectures de la mémoire (liens, composés, colonnes) sont dans `memory/archived.rs` (`impl ArchivedMemory`) ; ici : les noms
//! (`Symbols` archivé), la présentation (les tris de la façade, `render`), les natures, et le trait `Read` de `layer.rs` — donc tout
//! `walk.rs` (`step`, `fill`, `compare`, `plan`…) lit une archive comme il lit la base.
use crate::calque;
use crate::layer::Read;
use crate::memory::{ArchivedMemory, Families, Layout, Skeleton};
use crate::reserved::*;
use crate::symbols::ArchivedSymbols;
use crate::{sorted_by_count, ArchivedTakalaya, Count, LangId, NodeId, Takalaya, TakalayaError, PMI, RESERVED};
use rkyv::rend::u32_le;
use rustc_hash::FxHashMap;
use std::path::Path;

/// Au-delà de cette taille, l'ouverture ne valide plus les octets (la validation coûte ~0,3 ms par Mo) ; `check` le fait à la demande.
const VALIDATED_UP_TO: usize = 64 << 20;

/// Une vue archivée : le fichier mappé, et l'accès rkyv dedans. Le pointeur vit tant que la map vit : ils sont dans la même struct.
pub struct ArchivedView {
    _mapping: memmap2::Mmap,
    root_ptr: *const ArchivedTakalaya,
    /// L'index des mots des noms (D139), construit au premier `search_words` ; rien à l'ouverture (elle reste à ~0 ms).
    word_index: std::sync::OnceLock<crate::form::WordIndex>,
    /// La portée par calque (D142) : calque → [(nom, nœud)] dans la langue des textes, construite au premier `visible_names`.
    scope_index: std::sync::OnceLock<FxHashMap<NodeId, Vec<(String, NodeId)>>>,
    /// Les étendues par fichier (D144) : fichier → [(début, fin, nœud)] trié, construites au premier `nodes_at`.
    span_index: std::sync::OnceLock<SpanIndex>,
    /// Le chemin du fichier ouvert (D147 : le fichier de vecteurs est à côté, `<chemin>.vecteurs`).
    pub(crate) path: std::path::PathBuf,
    /// Les vecteurs de base (D147) : pas encore cherchés, absents, ou le fichier mappé ; rouvert après chaque `vectors_set`.
    pub(crate) vectors: std::sync::Mutex<crate::vectors::VectorsSlot>,
    /// Les versions posées sur l'archive (D149) : des piles de deltas lues par-dessus le fichier, jamais écrites dedans.
    pub(crate) versions: std::sync::Mutex<crate::archive_version::ArchiveVersions>,
}

/// L'index des étendues d'une archive (D144) : fichier → [(début, fin, nœud)], chaque liste triée.
type SpanIndex = FxHashMap<NodeId, Vec<(u32, u32, NodeId)>>;

// Le pointeur brut vise dans la map que la struct possède : la vue se partage entre fils comme la map elle-même.
unsafe impl Send for ArchivedView {}
unsafe impl Sync for ArchivedView {}

impl ArchivedView {
    /// open — À quoi ça sert : ouvrir une base sauvée sans la charger.
    /// Exemple (T8.12) : un fichier de 100 000 événements s'ouvre en moins de 1 ms ; un fichier absent rend `Err(Io(…))` ; un
    /// fichier de 23 octets de texte rend `Err(Corrupt(…))`, pas une panique (T8.13).
    /// Ce qu'elle fait : ouvre le fichier ; le mappe en mémoire (`Mmap::map`, un bloc `unsafe` : le fichier ne doit pas être modifié
    /// pendant qu'on le lit). Deux gardes, sinon `Corrupt` : la map doit être au moins aussi longue que la racine archivée (sinon
    /// `access_unchecked` panique au lieu d'échouer), et son adresse doit être un multiple de 16. Puis la racine : par
    /// `rkyv::access`, qui valide tout, si le fichier fait au plus 64 Mio ; par `access_unchecked`, sans validation, au-delà.
    /// Piège de syntaxe : on lie d'abord la référence dans une variable typée, puis on la convertit en pointeur brut.
    pub fn open(path: &Path) -> Result<ArchivedView, TakalayaError> {
        let file = std::fs::File::open(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mapping = unsafe { memmap2::Mmap::map(&file) }.map_err(|error| TakalayaError::Io(error.to_string()))?;
        if mapping.len() < size_of::<ArchivedTakalaya>() || !(mapping.as_ptr() as usize).is_multiple_of(16) {
            return Err(TakalayaError::Corrupt("fichier trop court ou non aligné".into()));
        }
        let root: &ArchivedTakalaya = if mapping.len() <= VALIDATED_UP_TO {
            rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&mapping[..]).map_err(|error| TakalayaError::Corrupt(error.to_string()))?
        } else {
            unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&mapping[..]) }
        };
        let root_ptr = root as *const ArchivedTakalaya;
        let allocated = root.ids.allocated();
        Ok(ArchivedView {
            _mapping: mapping,
            root_ptr,
            word_index: std::sync::OnceLock::new(),
            scope_index: std::sync::OnceLock::new(),
            span_index: std::sync::OnceLock::new(),
            path: path.to_path_buf(),
            vectors: std::sync::Mutex::new(crate::vectors::VectorsSlot::Unknown),
            versions: std::sync::Mutex::new(crate::archive_version::ArchiveVersions::new(allocated)),
        })
    }

    /// check — À quoi ça sert : la validation complète, à la demande : une fois après un `save`, pas à chaque ouverture.
    /// Exemple : `ArchivedView::check(&chemin)` rend `Ok(())` sur un fichier écrit par `save` ; sur un fichier tronqué, `Err(Corrupt)`.
    /// Ce qu'elle fait : lit tout le fichier dans un tampon aligné, appelle `rkyv::access` (la vérification complète des octets),
    /// rend rien de plus.
    pub fn check(path: &Path) -> Result<(), TakalayaError> {
        let raw_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(&raw_bytes);
        rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&aligned_bytes)
            .map(|_| ())
            .map_err(|error| TakalayaError::Corrupt(error.to_string()))
    }

    /// file_len — À quoi ça sert : la taille du fichier mappé, pour comparer à la mémoire résidente (T8.23).
    /// Exemple : 730 Mo pour une part de Wikipédia. Ce qu'elle fait : `self._mapping.len()`.
    pub fn file_len(&self) -> usize {
        self._mapping.len()
    }

    /// root — À quoi ça sert : la racine archivée, d'où partent toutes les lectures.
    /// Exemple : `self.root().lang` est le numéro archivé de la langue des textes.
    /// Ce qu'elle fait : rend `unsafe { &*self.root_ptr }` : le pointeur vit tant que la map vit, et ils sont dans la même struct.
    fn root(&self) -> &ArchivedTakalaya {
        unsafe { &*self.root_ptr }
    }

    /// memory — Ce qu'elle fait : rend `&self.root().memory`, la mémoire archivée (ses lectures : `memory/archived.rs`).
    pub fn memory(&self) -> &ArchivedMemory {
        &self.root().memory
    }

    /// symbols — Ce qu'elle fait : rend `&self.root().symbols`, la table des noms archivée.
    fn symbols(&self) -> &ArchivedSymbols {
        &self.root().symbols
    }

    /// text_lang_id — Ce qu'elle fait : le numéro archivé de la langue des textes (D55).
    pub(crate) fn text_lang_id(&self) -> LangId {
        self.root().lang.to_native()
    }

    /// layout — À quoi ça sert : la disposition de la base archivée (D58). Exemple : `layout().kind` vaut 1.
    /// Ce qu'elle fait : `self.memory().layout()`.
    pub fn layout(&self) -> Layout {
        self.memory().layout()
    }

    /// families — À quoi ça sert : les familles de la base archivée, lues dans le fichier (D58).
    /// Exemple : une base sauvée avec `stats: 1` rend `stats: 1`. Ce qu'elle fait : `self.layout().families`.
    pub fn families(&self) -> Families {
        self.layout().families
    }

    // ════ les noms (le `Symbols` archivé) ════

    /// lang_id — À quoi ça sert : le numéro d'une langue par son nom, sans rien créer (l'archive ne crée rien).
    /// Exemple : `lang_id("fr")` rend 1 dans une base `new("fr", …)` ; `lang_id("ja")` rend rien.
    /// Ce qu'elle fait : la position de la première langue archivée dont le nom est celui demandé.
    fn lang_id(&self, lang_name: &str) -> Option<LangId> {
        self.symbols().langs.iter().position(|language| &*language.name == lang_name).map(|index| index as LangId)
    }

    /// text_lang — Exemple : « fr ». Ce qu'elle fait : le nom de la langue archivée à l'index `lang`.
    pub fn text_lang(&self) -> &str {
        &self.symbols().langs[self.text_lang_id() as usize].name
    }

    /// name_in_id — Ce qu'elle fait : l'étiquette d'une notion dans une langue (par numéro) : la première paire de `of_notion` archivé
    /// dont la langue est celle demandée ; le texte de cette étiquette.
    fn name_in_id(&self, node_id: NodeId, lang_id: LangId) -> Option<&str> {
        let symbols = self.symbols();
        let labels = symbols.of_notion.get(&u32_le::from_native(node_id))?;
        let label_ref = labels.iter().find(|label_ref| label_ref.0.to_native() == lang_id)?;
        Some(&symbols.langs[lang_id as usize].labels[label_ref.1.to_native() as usize].text)
    }

    /// name — À quoi ça sert : le nom d'une notion, lu dans l'archive, sans reconstruire `Symbols` (T8.12 : identique à la base
    /// vivante, D55).
    /// Exemple : `name(corde)` rend « corde » ; `name(agent)` rend « agent » (sa seule étiquette, dans le vocabulaire).
    /// Ce qu'elle fait : lit le numéro de la langue des textes dans le champ `lang` de la racine archivée ; prend la liste
    /// `of_notion` archivée de la notion (rien si elle manque) ; y cherche la première paire dont la langue est ce numéro, sinon
    /// prend la première paire ; rend le texte de l'étiquette `.1` dans la langue `.0`.
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        let symbols = self.symbols();
        let text_lang_id = self.text_lang_id();
        let labels = symbols.of_notion.get(&u32_le::from_native(node_id))?;
        let label_ref = labels.iter().find(|label_ref| label_ref.0.to_native() == text_lang_id).or_else(|| labels.first())?;
        let (lang_id, label_id) = (label_ref.0.to_native(), label_ref.1.to_native());
        Some(&symbols.langs[lang_id as usize].labels[label_id as usize].text)
    }

    /// name_in — Exemple : `name_in(chat, "en")` rend « cat » après un `denote` ; `name_in(chat, "ja")` rend rien.
    /// Ce qu'elle fait : la langue par `lang_id` (rien si inconnue), puis `name_in_id`.
    pub fn name_in(&self, node_id: NodeId, lang_name: &str) -> Option<&str> {
        self.name_in_id(node_id, self.lang_id(lang_name)?)
    }

    /// id_in — Ce qu'elle fait : l'id d'une chaîne dans une langue archivée : `by_string` par `get_with` (une table archivée se consulte
    /// avec la clé cherchée et une fonction de comparaison avec une clé archivée), puis la première notion de `denotes`.
    pub(crate) fn id_in(&self, lang_id: LangId, text: &str) -> Option<NodeId> {
        let language = self.symbols().langs.get(lang_id as usize)?;
        let label_id = language.by_string.get_with(text, |query, archived_key| &**archived_key == query)?;
        language.labels[label_id.to_native() as usize].denotes.first().map(|entry| entry.0.to_native())
    }

    /// id — À quoi ça sert : l'id d'un mot de la langue des textes, lu dans l'archive.
    /// Exemple : `id("corde")` rend l'id de corde ; `id("inconnu")` rend rien. Ce qu'elle fait : `id_in(lang, text)`.
    pub fn id(&self, text: &str) -> Option<NodeId> {
        self.id_in(self.text_lang_id(), text)
    }

    /// vocabulary_id — Exemple : `vocabulary_id("assoc")` rend 2 ; `vocabulary_id("agent")` rend l'id du rôle créé au run.
    /// Ce qu'elle fait : `id_in(VOCABULARY, name)`.
    pub fn vocabulary_id(&self, name: &str) -> Option<NodeId> {
        self.id_in(VOCABULARY, name)
    }

    /// role — À quoi ça sert : l'id d'un rôle EXISTANT, par son nom ; l'archive ne crée rien (`Takalaya::role` crée, D56).
    /// Exemple : `role("agent")` rend l'id d'agent ; `role("verbe")` rend rien : « verbe » est dans le vocabulaire mais n'est pas un rôle ;
    /// `role("inconnu")` rend rien.
    /// Ce qu'elle fait : `vocabulary_id(name)`, gardé si `is(id, ROLE)`.
    pub fn role(&self, name: &str) -> Option<NodeId> {
        self.vocabulary_id(name).filter(|&node_id| self.is(node_id, ROLE))
    }

    /// candidates — Exemple : `candidates("fr", "army")` rend `[(army, 1)]` ; une langue inconnue rend `[]`.
    /// Ce qu'elle fait : la liste `denotes` de l'étiquette, en natif.
    pub fn candidates(&self, lang_name: &str, text: &str) -> Vec<(NodeId, Count)> {
        let Some(language) = self.lang_id(lang_name).and_then(|lang_id| self.symbols().langs.get(lang_id as usize)) else {
            return Vec::new();
        };
        match language.by_string.get_with(text, |query, archived_key| &**archived_key == query) {
            Some(label_id) => language.labels[label_id.to_native() as usize].denotes.iter().map(|entry| (entry.0.to_native(), entry.1.to_native())).collect(),
            None => Vec::new(),
        }
    }

    /// notion_count — Exemple : 5 après army, build, dam, agent, patient. Ce qu'elle fait : les entrées de `of_notion` moins les 55 réservés.
    pub fn notion_count(&self) -> usize {
        self.symbols().of_notion.len() - RESERVED.len()
    }

    /// allocated — Exemple : 61 après ces cinq mots. Ce qu'elle fait : `self.root().ids.allocated()` (le compteur archivé).
    pub fn allocated(&self) -> u32 {
        self.root().ids.allocated()
    }

    /// render — À quoi ça sert : la forme lisible d'un nœud, la règle de `Takalaya::render`.
    /// Exemple : `render(61)` rend « build{agent: army, patient: dam} » ; `render(57)` rend « army » ; un id sans nom ni tête, « #id ».
    /// Ce qu'elle fait : le nom s'il existe ; sinon la tête (sinon `#id`) et chaque (rôle, partie) rendue récursivement.
    pub fn render(&self, node_id: NodeId) -> String {
        if let Some(name) = self.name(node_id) {
            return name.to_string();
        }
        let Some(head_node_id) = self.memory().head(node_id) else {
            return format!("#{node_id}");
        };
        let rendered_parts: Vec<String> = self
            .memory()
            .parts(node_id)
            .into_iter()
            .map(|(role_node_id, part_node_id)| format!("{}: {}", self.name(role_node_id).unwrap_or("?"), self.render(part_node_id)))
            .collect();
        format!("{}{{{}}}", self.render(head_node_id), rendered_parts.join(", "))
    }

    // ════ les natures ════

    /// is — À quoi ça sert : « ce nœud est-il un … ? », la règle de `Takalaya::has_nature` : par son arête, ou par la nature de sa tête
    /// (les règles `par_tête` du schéma, D82, lues dans le fichier).
    /// Exemple : `is(build, verbe)` vrai ; `is(61, événement)` vrai (sa tête est un verbe) ; `is(61, COMPOSE)` vrai ; `is(army, ROLE)` faux.
    /// Ce qu'elle fait : `schema::is_nature` sur la vue archivée, sans cache.
    pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
        crate::schema::is_nature(self, &crate::schema::uncached(self), node_id, nature_node_id)
    }

    /// members — Exemple : `members(ROLE)` rend les 23 rôles réservés puis ceux du run, par id. Ce qu'elle fait : les sources de la tranche
    /// (nature, EST) de la nature, triées.
    pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId> {
        let mut node_ids = self.memory().sources(nature_node_id, self.families().nature, EST);
        node_ids.sort_unstable();
        node_ids
    }

    /// roles — Exemple : une base neuve rend les 23 rôles du vocabulaire ; après `role("agent")`, 24. Ce qu'elle fait : `members(ROLE)`.
    pub fn roles(&self) -> Vec<NodeId> {
        self.members(ROLE)
    }

    /// role_count — Ce qu'elle fait : `self.roles().len()`.
    pub fn role_count(&self) -> usize {
        self.roles().len()
    }

    // ════ le profil : les mêmes tris que la façade (D19 : compte décroissant, puis id) ════

    /// weight — À quoi ça sert : le compte d'un lien, lu dans l'archive.
    /// Exemple : `weight(guitare, assoc, corde)` rend `Some(12 400)`, comme la base vivante (T8.12).
    /// Ce qu'elle fait : `self.memory().weight(source, families.stats, rôle, cible)`.
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory().weight(source_node_id, self.families().stats, role_node_id, target_node_id)
    }

    /// weight_all — À quoi ça sert : le compte d'un lien, tous rôles additionnés, lu dans l'archive.
    /// Exemple : `weight_all(guitare, corde)` rend `Some(12 400)` ; vers une cible sans lien, rien.
    /// Ce qu'elle fait : `self.memory().weight_all(source, families.stats, cible)`.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory().weight_all(source_node_id, self.families().stats, target_node_id)
    }

    /// weight_in_family — Ce qu'elle fait : `self.memory().weight(source, famille, rôle, cible)` : une famille quelconque, libre ou déclarée.
    pub fn weight_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.memory().weight(source_node_id, family, role_node_id, target_node_id)
    }

    /// pmi — Exemple : après `sleep()` puis `save`, `pmi(army, agent, build)` rend le PMI calculé ; une arête absente, rien.
    /// Ce qu'elle fait : `self.memory().pmi(source, rôle, cible)`.
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
        self.memory().pmi(source_node_id, role_node_id, target_node_id)
    }

    /// links — Exemple : `links(army, agent)` rend `[(build, 3)]`, les plus comptés d'abord. Ce qu'elle fait :
    /// `sorted_by_count(self.memory().links(source, families.stats, rôle))`.
    pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory().links(source_node_id, self.families().stats, role_node_id))
    }

    /// links_in_family — Ce qu'elle fait : `sorted_by_count(self.memory().links(source, famille, rôle))`.
    pub fn links_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory().links(source_node_id, family, role_node_id))
    }

    /// links_all — À quoi ça sert : les cibles d'un nœud, tous rôles additionnés, les plus comptées d'abord.
    /// Exemple : `links_all(guitare)` rend `[(corde, 12 400), …]`. Ce qu'elle fait : `sorted_by_count(self.memory().links_all(…))`.
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory().links_all(source_node_id, self.families().stats))
    }

    /// links_typed — À quoi ça sert : les sorties du profil avec leur rôle : les actions du marcheur de Cortex.
    /// Exemple : `links_typed(army)` rend `[(agent, build, 3), (patient, destroy, 1)]`. Ce qu'elle fait : la famille comptée, triée par
    /// compte décroissant puis (rôle, cible) croissants — le tri de `Takalaya::links_typed`.
    pub fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        let mut edges = self.memory().links_typed(source_node_id, self.families().stats);
        edges.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)).then(left.1.cmp(&right.1)));
        edges
    }

    /// sources_all — Exemple : `sources_all(eat)` rend `[(cat, 6), (mouse, 6)]`, les plus comptées d'abord. Ce qu'elle fait :
    /// `sorted_by_count(self.memory().sources_all(cible, families.stats))`.
    pub fn sources_all(&self, target_node_id: NodeId) -> Vec<(NodeId, Count)> {
        sorted_by_count(self.memory().sources_all(target_node_id, self.families().stats))
    }

    /// sources_all_top — Ce qu'elle fait (D95) : `self.memory().sources_all_top(cible, families.stats, limit)`.
    pub fn sources_all_top(&self, target_node_id: NodeId, limit: usize) -> Vec<(NodeId, Count)> {
        self.memory().sources_all_top(target_node_id, self.families().stats, limit)
    }

    /// sources_in_family — Ce qu'elle fait : `self.memory().sources(cible, famille, rôle)`, triées par id.
    pub fn sources_in_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        let mut source_node_ids = self.memory().sources(target_node_id, family, role_node_id);
        source_node_ids.sort_unstable();
        source_node_ids
    }

    /// pmi_sums — Ce qu'elle fait : le corps commun de `links_pmi` et `links_lmi` : pour chaque arête comptée, la fonction donnée
    /// (compte, PMI) → poids, additionnée par cible ; les sommes positives, triées par poids décroissant puis id.
    fn pmi_sums(&self, source_node_id: NodeId, weight_of: impl Fn(Count, PMI) -> f32) -> Vec<(NodeId, f32)> {
        let mut sums: FxHashMap<NodeId, f32> = FxHashMap::default();
        for (key, count, pmi) in self.memory().edges_with_pmi(source_node_id, self.families().stats) {
            *sums.entry(key.node).or_insert(0.0) += weight_of(count, pmi);
        }
        let mut results: Vec<(NodeId, f32)> = sums.into_iter().filter(|&(_, weight)| weight > 0.0).collect();
        results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        results
    }

    /// links_pmi — Exemple : `links_pmi(water)` rend `[(oxygen, 3.1), …]` si la base a été sauvée après `sleep()` ; une arête au PMI nul
    /// n'est pas rendue. Ce qu'elle fait : `pmi_sums` avec le PMI seul.
    pub fn links_pmi(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        self.pmi_sums(source_node_id, |_, pmi| pmi)
    }

    /// links_lmi — Exemple : `links_lmi(water)` rend `[(oxygen, 41.2), …]`. Ce qu'elle fait : `pmi_sums` avec compte × PMI.
    pub fn links_lmi(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        self.pmi_sums(source_node_id, |count, pmi| count as f32 * pmi)
    }

    /// closests — Exemple : `closests(math)` rend `[(physique, 4/3 + 0,75)]`, les plus proches d'abord. Ce qu'elle fait :
    /// `self.memory().closests(source)`, trié par score décroissant (`total_cmp`) puis id.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut results = self.memory().closests(source_node_id);
        results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        results
    }

    /// closests_top — Ce qu'elle fait (D95) : `self.memory().closests_top(source, k)`, les `k` premiers de `closests`.
    pub fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        self.memory().closests_top(source_node_id, k)
    }

    /// derived — Exemple : `derived(renard, SIMILAIRE)` rend `[(chat, 0.82)]`. Ce qu'elle fait : la tranche (derived, rôle), chaque compte
    /// divisé par 1000, triée par confiance décroissante puis id.
    pub fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let mut derived: Vec<(NodeId, f32)> = self
            .memory()
            .links(source_node_id, self.families().derived, role_node_id)
            .into_iter()
            .map(|(target_node_id, count)| (target_node_id, count as f32 / 1000.0))
            .collect();
        derived.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        derived
    }

    // ════ les composés ════

    /// compound_count — Exemple : `compound_count(61)` rend `Some(2)`. Ce qu'elle fait : `self.memory().compound_count(composé)`.
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        self.memory().compound_count(compound_node_id)
    }

    /// is_compound — Ce qu'elle fait : `self.memory().is_compound(nœud)`.
    pub fn is_compound(&self, node_id: NodeId) -> bool {
        self.memory().is_compound(node_id)
    }

    /// head — Ce qu'elle fait : `self.memory().head(composé)`.
    pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.memory().head(compound_node_id)
    }

    /// parts — Ce qu'elle fait : `self.memory().parts(composé)`.
    pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        self.memory().parts(compound_node_id)
    }

    /// part — Ce qu'elle fait : `self.memory().part(composé, rôle)`.
    pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.memory().part(compound_node_id, role_node_id)
    }

    /// occurrences — Ce qu'elle fait : `self.memory().occurrences(nœud, rôle)`.
    pub fn occurrences(&self, node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        self.memory().occurrences(node_id, role_node_id)
    }

    /// occurrences_all — Exemple : `occurrences_all(cat)` rend `[e]` ; `occurrences_all(eat)` aussi (la tête compte). Ce qu'elle fait : les
    /// sources de la famille des structures, triées par id, sans doublon — la règle de `Takalaya::occurrences_all`.
    pub fn occurrences_all(&self, node_id: NodeId) -> Vec<NodeId> {
        let mut compound_node_ids: Vec<NodeId> =
            self.memory().sources_all(node_id, self.families().structure).into_iter().map(|(compound_node_id, _)| compound_node_id).collect();
        compound_node_ids.sort_unstable();
        compound_node_ids.dedup();
        compound_node_ids
    }

    /// exits — Ce qu'elle fait (D116) : `exits_of` sur l'archive, avec `occurrences_all` (rien n'est chargé).
    pub fn exits(&self, node_id: NodeId, limit: Option<usize>) -> crate::exits::Exits {
        crate::exits::exits_of(self, node_id, self.occurrences_all(node_id), limit)
    }

    /// find — Ce qu'elle fait : `self.memory().find(&Skeleton::canonical(&layout, tête, parties))`.
    pub fn find(&self, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
        self.memory().find(&Skeleton::canonical(&self.layout(), head_node_id, parts))
    }

    /// matching — Ce qu'elle fait : la règle de `Takalaya::matching` : les contraintes (structure, kind, tête), (structure, rôle, partie)
    /// et (nature, EST, nature), passées à `ArchivedMemory::matching` (ou, si un rôle a des rangs, à `calque::matching_any` sur
    /// l'archive, étape 11), les résultats triés par compte décroissant.
    pub fn matching(&self, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)], forbidden: &[(NodeId, NodeId)], natures: &[NodeId]) -> Vec<NodeId> {
        if let Some(constraints) = calque::ranked_constraints(self, head_node_id, parts, forbidden, natures) {
            // étape 11 (D66) : un rôle qui a des rangs vaut lui-même et tous ses rangs
            let mut results = calque::matching_any(self, &constraints, &calque::expand_forbidden(self, forbidden));
            results.sort_by_key(|&compound_node_id| std::cmp::Reverse(self.memory().compound_count(compound_node_id).unwrap_or(0)));
            return results;
        }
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
        let mut results = self.memory().matching(&constraints, forbidden);
        results.sort_by_key(|&compound_node_id| std::cmp::Reverse(self.memory().compound_count(compound_node_id).unwrap_or(0)));
        results
    }

    /// top_level — Ce qu'elle fait : la règle de `Takalaya::top_level` : les composés dont ce verbe est la tête et qui ne sont la partie
    /// d'aucun autre, les plus lus d'abord.
    pub fn top_level(&self, verb_node_id: NodeId) -> Vec<NodeId> {
        let memory = self.memory();
        let mut compound_node_ids: Vec<NodeId> =
            memory.occurrences(verb_node_id, KIND).into_iter().filter(|&compound_node_id| memory.is_top_level(compound_node_id)).collect();
        compound_node_ids.sort_by_key(|&compound_node_id| std::cmp::Reverse(memory.compound_count(compound_node_id).unwrap_or(0)));
        compound_node_ids
    }

    /// depth — Ce qu'elle fait : `self.memory().depth(composé)`.
    pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
        self.memory().depth(compound_node_id)
    }

    /// is_negated — Ce qu'elle fait : la règle de `Takalaya::is_negated` : une des paires de l'office `négation` (D83) est une partie.
    pub fn is_negated(&self, compound_node_id: NodeId) -> bool {
        crate::schema::is_negated_in(self, compound_node_id, &crate::schema::negation_pairs(self))
    }

    /// prose_role — Ce qu'elle fait : un rôle de la prose par son nom dans le vocabulaire (D84 : les noms de la prose sont globaux).
    fn prose_role(&self, name: &str) -> Option<NodeId> {
        self.vocabulary_id(name)
    }

    /// modality / tense / aspect / quantifier — Ce qu'elles font : `part` avec le rôle de la prose de ce nom (rien sans prose).
    pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.part(compound_node_id, self.prose_role("modalité")?)
    }
    pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.part(compound_node_id, self.prose_role("temps")?)
    }
    pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId> {
        self.part(compound_node_id, self.prose_role("aspect")?)
    }
    pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId> {
        self.part(group_node_id, self.prose_role("quant")?)
    }

    // ════ les colonnes ════

    /// numeric — Exemple : `numeric(71)` rend `Some(20.0)`. Ce qu'elle fait : `self.memory().numeric(nœud)`.
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.memory().numeric(node_id)
    }

    /// quantities — Ce qu'elle fait : la règle de `Takalaya::quantities` : pour chaque cible du rôle, (le nombre de sa partie à un rôle
    /// de l'office `mesure`, D83 ; sa tête ; sa partie au rôle `cmp` de la prose ; le compte) ; une cible qui n'est pas une quantité est
    /// sautée.
    pub fn quantities(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(f64, NodeId, Option<NodeId>, Count)> {
        let memory = self.memory();
        let measure_roles = crate::schema::office_roles(self, OFFICE_MESURE);
        let cmp_role = self.prose_role("cmp");
        memory
            .links(source_node_id, self.families().stats, role_node_id)
            .into_iter()
            .filter_map(|(node_id, count)| {
                let unit = memory.head(node_id)?;
                let value = measure_roles.iter().find_map(|&measure_role| memory.numeric(memory.part(node_id, measure_role)?))?;
                Some((value, unit, cmp_role.and_then(|cmp_role| memory.part(node_id, cmp_role)), count))
            })
            .collect()
    }

    /// provenance — Exemple : les ids des documents d'un composé ; sans document, une liste vide. Ce qu'elle fait : `self.memory().provenance(…)`.
    pub fn provenance(&self, compound_node_id: NodeId) -> Vec<NodeId> {
        self.memory().provenance(compound_node_id)
    }

    /// seen — Ce qu'elle fait : `self.memory().seen(composé)`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.memory().seen(compound_node_id)
    }

    /// surface — Exemple : `surface(e, "en")` rend « No dog can fly » ; une langue inconnue rend rien. Ce qu'elle fait :
    /// `self.memory().surface(composé, lang_id(langue)?)`.
    pub fn surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str> {
        self.memory().surface(compound_node_id, self.lang_id(lang_name)?)
    }

    /// confidence — Ce qu'elle fait : `self.memory().confidence(nœud)`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.memory().confidence(node_id)
    }

    /// motifs — Ce qu'elle fait : `self.memory().motifs()`, triés par la liste des rôles puis la tête (le tri de la façade).
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        let mut motifs = self.memory().motifs();
        motifs.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        motifs
    }
}

impl ArchivedView {
    // ════ étape 11 : les calques, la portée, les étendues, les comptes par sous-arbre (F11, D73) — les lectures de la façade ════

    /// label_of — Ce qu'elle fait : le numéro de l'étiquette d'une chaîne dans une langue archivée (`by_string`, `get_with`).
    pub(crate) fn label_of(&self, lang_id: LangId, text: &str) -> Option<u32> {
        let language = self.symbols().langs.get(lang_id as usize)?;
        language.by_string.get_with(text, |query, archived_key| &**archived_key == query).map(|label_id| label_id.to_native())
    }

    /// scoped_get — Ce qu'elle fait : un étage de la portée (D65) lu dans l'archive : (langue, étiquette, calque) → nœud.
    fn scoped_get(&self, lang_id: LangId, label_id: u32, calque_node_id: NodeId) -> Option<NodeId> {
        self.symbols()
            .scoped
            .get_with(&(lang_id, label_id, calque_node_id), |query, archived| {
                archived.0.to_native() == query.0 && archived.1.to_native() == query.1 && archived.2.to_native() == query.2
            })
            .map(|node_id| node_id.to_native())
    }

    /// scoped_candidates — Ce qu'elle fait (D76) : tous les nœuds qu'un nom désigne dans un calque, lus dans l'archive : la liste des
    /// homonymes s'il y en a, sinon le nœud de `scoped`.
    pub(crate) fn scoped_candidates(&self, lang_id: LangId, label_id: u32, calque_node_id: NodeId) -> Vec<NodeId> {
        let homonyms = self.symbols().scoped_homonyms.get_with(&(lang_id, label_id, calque_node_id), |query, archived| {
            archived.0.to_native() == query.0 && archived.1.to_native() == query.1 && archived.2.to_native() == query.2
        });
        match homonyms {
            Some(node_ids) => node_ids.iter().map(|node_id| node_id.to_native()).collect(),
            None => self.scoped_get(lang_id, label_id, calque_node_id).into_iter().collect(),
        }
    }

    /// calque_parent — Exemple : `calque_parent(est_date)` rend `Some(dates)`, lu dans le fichier. Ce qu'elle fait : `calque::parent`.
    pub fn calque_parent(&self, node_id: NodeId) -> Option<NodeId> {
        calque::parent(self, node_id)
    }

    /// root_calques — Exemple (D134) : les calques sans parent, triés par id, lus dans le fichier. Ce qu'elle fait : `calque::roots`.
    pub fn root_calques(&self) -> Vec<NodeId> {
        calque::roots(self)
    }

    /// calque_path — Exemple : `[est_date, dates, poc]`. Ce qu'elle fait : `calque::path`.
    pub fn calque_path(&self, node_id: NodeId) -> Vec<NodeId> {
        calque::path(self, node_id)
    }

    /// calque_members — Exemple : `calque_members(dates, Some(python_fonction))` rend `[est_date, autre]`. Ce qu'elle fait :
    /// `calque::members`.
    pub fn calque_members(&self, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Vec<NodeId> {
        calque::members(self, calque_node_id, type_node_id)
    }

    /// calque_type — Exemple : `Some(python_fonction)`. Ce qu'elle fait : `calque::type_of`.
    pub fn calque_type(&self, node_id: NodeId) -> Option<NodeId> {
        calque::type_of(self, node_id)
    }

    /// is_in_calque — Exemple : `is_in_calque(est_date, poc)` vrai. Ce qu'elle fait : `calque::is_in_subtree`.
    pub fn is_in_calque(&self, node_id: NodeId, calque_node_id: NodeId) -> bool {
        calque::is_in_subtree(self, node_id, calque_node_id)
    }

    /// rules_of — Exemple (D79) : `rules_of(fonction)` rend les règles actives rangées dans `fonction`, lues dans le fichier. Ce qu'elle
    /// fait : `schema::rules_in`.
    pub fn rules_of(&self, anchor_node_id: NodeId) -> Vec<NodeId> {
        crate::schema::rules_in(self, anchor_node_id).into_iter().map(|rule| rule.id).collect()
    }

    /// rule — Exemple : `rule(950)` rend la règle `contient fonction`, comme `Takalaya::rule`. Ce qu'elle fait : `schema::read_rule`.
    pub fn rule(&self, rule_node_id: NodeId) -> Option<crate::schema::Rule> {
        crate::schema::read_rule(self, rule_node_id)
    }

    /// effective_rules — Ce qu'elle fait (D81) : `schema::effective_rules` sur le fichier.
    pub fn effective_rules(&self, node_id: NodeId) -> Vec<crate::schema::Rule> {
        crate::schema::effective_rules(self, node_id)
    }

    /// offices — Exemple (D83) : `offices(OFFICE_NEGATION)` rend `[(r, polarité, Some(non))]`. Ce qu'elle fait : `schema::offices`.
    pub fn offices(&self, office_node_id: NodeId) -> Vec<(NodeId, NodeId, Option<NodeId>)> {
        crate::schema::offices(self, office_node_id)
    }

    /// schema_entry — Exemple (D76, D133) : `schema_entry(python, "paramètre", TYPE)` rend le type, lu dans le fichier. Ce qu'elle
    /// fait : la règle de `Takalaya::schema_entry` : les candidats de la portée propre du calque dans la table du vocabulaire archivée
    /// (`scoped_candidates`), gardé le premier de cette nature (`schema::has_entry_nature`).
    pub fn schema_entry(&self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId> {
        let label_id = self.label_of(VOCABULARY, name)?;
        self.scoped_candidates(VOCABULARY, label_id, container_node_id)
            .into_iter()
            .find(|&node_id| crate::schema::has_entry_nature(self, node_id, nature_node_id))
    }

    /// calque_schema — Exemple : `calque_schema(est_date)` rend `Some(schéma:python)`. Ce qu'elle fait : `schema::schema_of`.
    pub fn calque_schema(&self, calque_node_id: NodeId) -> Option<NodeId> {
        crate::schema::schema_of(self, calque_node_id).map(|(_, schema_node_id)| schema_node_id)
    }

    /// resolve_name_in — Exemple : `resolve_name_in("en", "b", calcul)` rend `Ok(Some(#7001))` ; une langue inconnue rend `Ok(None)` ;
    /// un nom de schéma porté par un type et un rôle, `Err(AmbiguousName)` (D76).
    /// Ce qu'elle fait : la règle de `Takalaya::resolve_name_in` : `calque::resolve_scoped` avec la portée archivée (tous les candidats
    /// de chaque étage) et les règles de portée lues dans le fichier (D75), puis la base si la recherche reste ouverte.
    pub fn resolve_name_in(&self, lang_name: &str, text: &str, from_node_id: NodeId) -> Result<Option<NodeId>, crate::TakalayaError> {
        let Some(lang_id) = self.lang_id(lang_name) else { return Ok(None) };
        self.resolve_name_lang(lang_id, text, from_node_id, None)
    }

    /// resolve_name_as — Exemple (D76) : `resolve_name_as("vocabulaire", "paramètre", python, TYPE)` rend le type. Ce qu'elle fait : la
    /// règle de `Takalaya::resolve_name_as`, lue dans l'archive.
    pub fn resolve_name_as(&self, lang_name: &str, text: &str, from_node_id: NodeId, nature_node_id: NodeId) -> Option<NodeId> {
        let lang_id = self.lang_id(lang_name)?;
        self.resolve_name_lang(lang_id, text, from_node_id, Some(nature_node_id)).ok().flatten()
    }

    /// resolve_name_lang — Ce qu'elle fait : la résolution de la façade (`Takalaya::resolve_name_lang`), sur l'archive.
    fn resolve_name_lang(&self, lang_id: LangId, text: &str, from_node_id: NodeId, nature_node_id: Option<NodeId>) -> Result<Option<NodeId>, crate::TakalayaError> {
        let Some(label_id) = self.label_of(lang_id, text) else { return Ok(None) };
        let has_nature = |node_id: NodeId| nature_node_id.is_none_or(|nature_node_id| calque::has_nature_edge(self, node_id, nature_node_id));
        let lookup = |calque_node_id: NodeId| -> calque::Lookup {
            let mut candidates = self.scoped_candidates(lang_id, label_id, calque_node_id);
            candidates.retain(|&node_id| has_nature(node_id));
            calque::Lookup::from_candidates(candidates)
        };
        match calque::resolve_scoped(self, &crate::schema::uncached(self), from_node_id, &lookup) {
            calque::Scoped::Found(node_id) => Ok(Some(node_id)),
            calque::Scoped::Closed => Ok(None),
            calque::Scoped::Open => Ok(self.id_in(lang_id, text).filter(|&node_id| has_nature(node_id))),
            calque::Scoped::Ambiguous { calque, candidates } => {
                Err(crate::TakalayaError::AmbiguousName { text: text.to_string(), calque, candidates })
            }
        }
    }

    /// resolve_name — Exemple : `resolve_name("FORME_DATE", est_date)`. Ce qu'elle fait : `resolve_name_in` dans la langue des textes,
    /// où un homonyme de portée ne s'écrit jamais (D76).
    pub fn resolve_name(&self, text: &str, from_node_id: NodeId) -> Option<NodeId> {
        let lang_id = self.lang_id(self.text_lang())?;
        self.resolve_name_lang(lang_id, text, from_node_id, None)
            .expect("D76 : les homonymes de portée ne s'écrivent que dans la table du vocabulaire, jamais dans la langue des textes")
    }

    /// denotations_in — Exemple : `denotations_in("en", "b")` rend `[(calcul, #7001), (double, #7002)]`. Ce qu'elle fait : la liste
    /// archivée `scoped_by_label`, en natif, triée.
    pub fn denotations_in(&self, lang_name: &str, text: &str) -> Vec<(NodeId, NodeId)> {
        let Some(lang_id) = self.lang_id(lang_name) else { return Vec::new() };
        let Some(label_id) = self.label_of(lang_id, text) else { return Vec::new() };
        let mut entries: Vec<(NodeId, NodeId)> = self
            .symbols()
            .scoped_by_label
            .get_with(&(lang_id, label_id), |query, archived| archived.0.to_native() == query.0 && archived.1.to_native() == query.1)
            .map(|entries| entries.iter().map(|entry| (entry.0.to_native(), entry.1.to_native())).collect())
            .unwrap_or_default();
        entries.sort_unstable();
        entries
    }

    /// denotations — Ce qu'elle fait : `denotations_in` dans la langue des textes.
    pub fn denotations(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        self.denotations_in(self.text_lang(), text)
    }

    /// ranks_of — Exemple : `ranks_of(argument)` rend `[argument#1, argument#2]`. Ce qu'elle fait : `calque::ranks_of`, trié.
    pub fn ranks_of(&self, role_node_id: NodeId) -> Vec<NodeId> {
        let mut rank_node_ids = calque::ranks_of(self, role_node_id);
        rank_node_ids.sort_unstable();
        rank_node_ids
    }

    /// general_role — Exemple : `general_role(argument#2)` rend `argument`. Ce qu'elle fait : `calque::general_role`.
    pub fn general_role(&self, role_node_id: NodeId) -> NodeId {
        calque::general_role(self, role_node_id)
    }

    /// callers — Exemple : `callers(est_date, fonction)` rend `[(l'appel, Some(ecrire_operation))]`. Ce qu'elle fait : la règle de
    /// `Takalaya::callers` sur l'archive.
    pub fn callers(&self, target_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Option<NodeId>)> {
        let mut occurrence_node_ids: Vec<NodeId> = calque::with_ranks(self, role_node_id)
            .into_iter()
            .flat_map(|any_role_node_id| self.memory().occurrences(target_node_id, any_role_node_id))
            .collect();
        occurrence_node_ids.sort_unstable();
        occurrence_node_ids.dedup();
        occurrence_node_ids.into_iter().map(|occurrence_node_id| (occurrence_node_id, calque::parent(self, occurrence_node_id))).collect()
    }

    /// matching_any — Ce qu'elle fait : la règle de `Takalaya::matching_any` sur l'archive (têtes, parties en alternatives, rangs
    /// développés), triée par compte décroissant.
    pub fn matching_any(&self, head_node_ids: &[NodeId], parts: &[(Vec<NodeId>, Vec<NodeId>)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        let structure_family = self.families().structure;
        let mut constraints: Vec<(u8, Vec<NodeId>, Vec<NodeId>)> = Vec::new();
        if !head_node_ids.is_empty() {
            constraints.push((structure_family, vec![KIND], head_node_ids.to_vec()));
        }
        for (role_node_ids, node_ids) in parts {
            let expanded_role_node_ids: Vec<NodeId> = role_node_ids.iter().flat_map(|&role_node_id| calque::with_ranks(self, role_node_id)).collect();
            constraints.push((structure_family, expanded_role_node_ids, node_ids.clone()));
        }
        let mut results = calque::matching_any(self, &constraints, &calque::expand_forbidden(self, forbidden));
        results.sort_by_key(|&compound_node_id| std::cmp::Reverse(self.memory().compound_count(compound_node_id).unwrap_or(0)));
        results
    }

    /// span — Exemple : `span(littéral)` rend `Some((dates, 13, 35))`. Ce qu'elle fait : `ArchivedMemory::span`.
    pub fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory().span(node_id)
    }

    /// source — Exemple : `source(dates)` rend le texte, lu en place. Ce qu'elle fait : `ArchivedMemory::source`.
    pub fn source(&self, file_calque_node_id: NodeId) -> Option<&str> {
        self.memory().source(file_calque_node_id)
    }

    /// span_line — Exemple : `Some(3)` pour un nœud de la troisième ligne. Ce qu'elle fait : la règle de `Takalaya::span_line`.
    pub fn span_line(&self, node_id: NodeId) -> Option<u32> {
        let (file_node_id, start, _) = self.span(node_id)?;
        let text = self.source(file_node_id)?;
        Some(1 + text.as_bytes()[..start as usize].iter().filter(|&&byte| byte == b'\n').count() as u32)
    }

    /// render_source — À quoi ça sert : le texte d'un fichier tel que la base archivée le garde (l'archive n'a pas de version : elle
    /// est en lecture seule). Exemple : rend le texte de `dates.py` octet pour octet. Ce qu'elle fait : `source`, ou `NoSource`.
    pub fn render_source(&self, file_calque_node_id: NodeId) -> Result<String, TakalayaError> {
        self.source(file_calque_node_id).map(str::to_string).ok_or(TakalayaError::NoSource(file_calque_node_id))
    }

    /// subtree_weight — Exemple : `subtree_weight(K, chat, agent, courir)` rend `Some(3)`. Ce qu'elle fait : la règle de
    /// `Takalaya::subtree_weight` : le compte rangé par la nuit s'il existe, sinon `calque::subtree_profile` sur l'archive.
    pub fn subtree_weight(&self, calque_node_id: NodeId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        let key = crate::memory::Key::new(self.families().stats, role_node_id, target_node_id);
        if let Some(cached) = self.memory().subtree_count(calque_node_id, source_node_id, key) {
            return cached;
        }
        calque::subtree_profile(self, calque_node_id).get(&(source_node_id, role_node_id, target_node_id)).copied()
    }
}

impl crate::form::Names for ArchivedView {
    fn name_of(&self, node_id: NodeId) -> Option<&str> {
        ArchivedView::name(self, node_id)
    }
    fn span_of(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory().span(node_id)
    }
    fn notion_of(&self, text: &str) -> Option<NodeId> {
        self.id(text)
    }
    fn scoped_nodes_of(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        self.denotations(text)
    }
}

impl ArchivedView {
    // ════ D138 à D141 : les formes, les mots, l'ordre du texte, l'appartenance — les mêmes lectures que la façade, sur le fichier ════

    /// parts_ordered — Exemple (D140) : `[(cible#1, nom), (valeur, appel), (dans, log.py), (octet, 84)]`. Ce qu'elle fait :
    /// `form::parts_ordered` sur l'archive.
    pub fn parts_ordered(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        crate::form::parts_ordered(self, self, compound_node_id)
    }

    /// form_key — Exemple (D138) : la même clé que `Takalaya::form_key` pour le même composé. Ce qu'elle fait : `form::form_key`.
    pub fn form_key(&self, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Option<u64> {
        crate::form::form_key(self, self, compound_node_id, fixed_roles)
    }

    /// form_leaves — Exemple (D138) : `[logging, getLogger, name]`. Ce qu'elle fait : `form::form_leaves`.
    pub fn form_leaves(&self, compound_node_id: NodeId, fixed_roles: &[NodeId]) -> Vec<NodeId> {
        crate::form::form_leaves(self, self, compound_node_id, fixed_roles)
    }

    /// form_index — Exemple (D138) : sur `code-stdlib.rkyv`, 731 420 composés en ~1,5 s ; le fichier n'est pas copié (l'index : 24
    /// octets par composé). Ce qu'elle fait : `FormIndex::build` sur l'archive, jusqu'à `allocated()`.
    pub fn form_index(&self, fixed_roles: &[NodeId]) -> crate::form::FormIndex {
        crate::form::FormIndex::build(self, self, self.allocated(), fixed_roles)
    }

    /// in_calque_many — Exemple (D141) : `[true, false]`. Ce qu'elle fait : `form::in_calque_many` sur l'archive.
    pub fn in_calque_many(&self, node_ids: &[NodeId], calque_node_id: NodeId) -> Vec<bool> {
        crate::form::in_calque_many(self, node_ids, calque_node_id)
    }

    /// scope_index — Ce qu'elle fait (D142) : calque → [(nom, nœud)] pour la langue des textes, construit au premier appel depuis la table
    /// archivée `scoped_by_label` (toutes les dénotations de portée, homonymes compris), chaque liste triée.
    pub(crate) fn scope_index(&self) -> &FxHashMap<NodeId, Vec<(String, NodeId)>> {
        self.scope_index.get_or_init(|| {
            let symbols = self.symbols();
            let lang_id = self.text_lang_id();
            let language = &symbols.langs[lang_id as usize];
            let mut index: FxHashMap<NodeId, Vec<(String, NodeId)>> = FxHashMap::default();
            for (key, entries) in symbols.scoped_by_label.iter() {
                if key.0.to_native() != lang_id {
                    continue;
                }
                let text = &language.labels[key.1.to_native() as usize].text;
                for entry in entries.iter() {
                    index.entry(entry.0.to_native()).or_default().push((text.to_string(), entry.1.to_native()));
                }
            }
            for entries in index.values_mut() {
                entries.sort_unstable();
            }
            index
        })
    }

    /// visible_names — Exemple (D142) : les mêmes noms, dans le même ordre, que `Takalaya::visible_names` sur la base chargée (T11.74).
    /// Ce qu'elle fait : `calque::visible_names` sur l'archive, les règles lues dans le fichier (`schema::uncached`), la portée de chaque
    /// calque dans `scope_index`.
    pub fn visible_names(&self, from_node_id: NodeId, excluded: &[NodeId]) -> Vec<crate::calque::VisibleName> {
        let index = self.scope_index();
        calque::visible_names(self, &crate::schema::uncached(self), from_node_id, excluded, &|calque_node_id| {
            index.get(&calque_node_id).cloned().unwrap_or_default()
        })
    }

    /// span_index — Ce qu'elle fait (D144) : fichier → [(début, fin, nœud)] trié, construit au premier appel depuis la table archivée des
    /// étendues.
    fn span_index(&self) -> &SpanIndex {
        self.span_index.get_or_init(|| {
            let mut index: FxHashMap<NodeId, Vec<(u32, u32, NodeId)>> = FxHashMap::default();
            for (node_id, file_node_id, start, end) in self.memory().all_spans() {
                index.entry(file_node_id).or_default().push((start, end, node_id));
            }
            for entries in index.values_mut() {
                entries.sort_unstable();
            }
            index
        })
    }

    /// nodes_at — Exemple (D144) : `nodes_at(log.py, 84, 123)` rend `[l'affectation]`, comme `Takalaya::nodes_at`. Ce qu'elle fait : la
    /// plage (début, fin) dans la liste triée du fichier (deux recherches dichotomiques).
    pub fn nodes_at(&self, file_calque_node_id: NodeId, start: u32, end: u32) -> Vec<NodeId> {
        let Some(entries) = self.span_index().get(&file_calque_node_id) else { return Vec::new() };
        let from = entries.partition_point(|&(span_start, span_end, _)| (span_start, span_end) < (start, end));
        let to = entries.partition_point(|&(span_start, span_end, _)| (span_start, span_end) <= (start, end));
        entries[from..to].iter().map(|&(_, _, node_id)| node_id).collect()
    }

    /// word_index — Ce qu'elle fait : l'index des mots de la langue des textes, construit au premier appel (`OnceLock`), gardé ensuite.
    fn word_index(&self) -> &crate::form::WordIndex {
        self.word_index.get_or_init(|| {
            let language = &self.symbols().langs[self.text_lang_id() as usize];
            crate::form::WordIndex::build(language.labels.iter().map(|label| &*label.text))
        })
    }

    /// search_words — Exemple (D139) : `search_words("logger", Some(10))` rend les dix premiers (calque ou rien, nœud, nom) dont le nom
    /// contient le mot « logger » (`getLogger`, `Logger`…), comme `Takalaya::search_words`. Ce qu'elle fait : la règle de la façade, sur
    /// les tables archivées (`scoped_by_label` pour les dénotations de portée, `denotes` pour celles de la base).
    pub fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<crate::form::WordHit> {
        let lang_id = self.text_lang_id();
        let symbols = self.symbols();
        let language = &symbols.langs[lang_id as usize];
        let mut hits: Vec<crate::form::WordHit> = Vec::new();
        for &label_id in self.word_index().labels_with(word) {
            let label = &language.labels[label_id as usize];
            let text = label.text.to_string();
            if let Some(entries) = symbols
                .scoped_by_label
                .get_with(&(lang_id, label_id), |query, archived| archived.0.to_native() == query.0 && archived.1.to_native() == query.1)
            {
                for entry in entries.iter() {
                    hits.push((Some(entry.0.to_native()), entry.1.to_native(), text.clone()));
                }
            }
            for entry in label.denotes.iter() {
                hits.push((None, entry.0.to_native(), text.clone()));
            }
        }
        crate::form::sort_hits(hits, limit)
    }
}

/// `walk.rs` lit une archive comme il lit la base (le trait de l'étape 5) : `step(&view, …)`, `fill(&view, …)` sont le même code que
/// sur `Memory`. Chaque méthode appelle la lecture de `ArchivedView` du même nom ; les tris en plus ne changent rien au raisonneur.
impl Read for ArchivedView {
    fn layout(&self) -> Layout {
        ArchivedView::layout(self)
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        ArchivedView::links_typed(self, source_node_id)
    }
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        ArchivedView::links(self, source_node_id, role_node_id)
    }
    fn out_count(&self, source_node_id: NodeId) -> Count {
        self.memory().out_count(source_node_id, self.families().stats)
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        ArchivedView::closests(self, source_node_id)
    }
    fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        ArchivedView::closests_top(self, source_node_id, k)
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        self.memory().motif_confidence(role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        ArchivedView::head(self, compound_node_id)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        ArchivedView::parts(self, compound_node_id)
    }
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        ArchivedView::part(self, compound_node_id, role_node_id)
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        ArchivedView::compound_count(self, compound_node_id)
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        ArchivedView::numeric(self, node_id)
    }
    /// derived — Ce qu'elle fait : la tranche (derived, rôle) en comptes bruts (millièmes), ce que le raisonneur attend.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.memory().links(source_node_id, self.families().derived, role_node_id)
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        ArchivedView::occurrences(self, part_node_id, role_node_id)
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        self.memory().matching(constraints, forbidden)
    }
    fn is_compound(&self, node_id: NodeId) -> bool {
        ArchivedView::is_compound(self, node_id)
    }
    fn links_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.memory().links(source_node_id, family, role_node_id)
    }
    fn sources_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        self.memory().sources(target_node_id, family, role_node_id)
    }
    fn edges_out(&self, source_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.memory().all_out(source_node_id).into_iter().map(|(key, count)| (key.family(), key.role(), key.node, count)).collect()
    }
    fn edges_in(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, NodeId, Count)> {
        self.memory().all_in(target_node_id).into_iter().map(|(key, count)| (key.family(), key.role(), key.node, count)).collect()
    }
    fn exists(&self, node_id: NodeId) -> bool {
        self.memory().exists(node_id)
    }
    fn in_degree(&self, target_node_id: NodeId) -> usize {
        self.memory().in_degree(target_node_id)
    }
    fn edges_in_visit(&self, target_node_id: NodeId, visit: &mut dyn FnMut(u8, NodeId, NodeId, Count) -> bool) {
        self.memory().in_visit(target_node_id, visit)
    }
    fn in_slices(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, usize)> {
        self.memory().in_slices(target_node_id)
    }
    fn first_source_of_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.memory().first_source(target_node_id, family, role_node_id)
    }
    fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory().span(node_id)
    }
    fn first_link_of_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.memory().first_link(source_node_id, family, role_node_id)
    }
    fn has_edge(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        self.memory().has(source_node_id, family, role_node_id, target_node_id)
    }
}

/// D149 : une version se pose sur une archive : `Fold<'_, ArchivedView>` lit la pile par-dessus le fichier mappé.
impl crate::layer::FoldBase for ArchivedView {
    fn base_exists(&self, node_id: NodeId) -> bool {
        self.memory().exists(node_id)
    }
    fn base_find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        self.memory().find(skeleton)
    }
    fn base_out_get(&self, source_node_id: NodeId, key: crate::memory::Key) -> Option<Count> {
        self.memory().out_get(source_node_id, key)
    }
    fn base_out_range(&self, source_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(crate::memory::Key, Count)) {
        self.memory().out_range_visit(source_node_id, low, high, visit)
    }
    fn base_in_range(&self, target_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(crate::memory::Key, Count)) {
        self.memory().in_range_visit(target_node_id, low, high, visit)
    }
}

impl Takalaya {
    /// open_or_rebuild — À quoi ça sert : ouvrir le cache archivé, ou, s'il est absent ou illisible, le refaire depuis le canonique.
    /// Exemple : un fichier écrit par une version précédente que `open` refuse : il est rechargé par `load`, réécrit par `save`, et
    /// rouvert.
    /// Ce qu'elle fait : si `ArchivedView::open(path)` réussit, le rend ; sinon `Takalaya::load(path)?`, puis `save(path)?`, puis rend
    /// `ArchivedView::open(path)`.
    pub fn open_or_rebuild(path: &Path) -> Result<ArchivedView, TakalayaError> {
        match ArchivedView::open(path) {
            Ok(view) => Ok(view),
            Err(_) => {
                let takalaya = Takalaya::load(path)?;
                takalaya.save(path)?;
                ArchivedView::open(path)
            }
        }
    }
}

// ═══════════════════════════════════════ D60 : plusieurs archives, une seule base en lecture ═══════════════════════════════════════

/// Un identifiant dans `Archives` : `base << 40 | id` (un `u64`). Les 40 bits bas portent l'id dans sa base (un `u32`, il tient) ;
/// les 24 bits hauts, l'indice de la base (jusqu'à 16 millions de bases). Le choix du `u64` plutôt que d'une paire : Cortex range des
/// ids dans des tableaux numpy et des dicts ; un entier y passe tel quel, une paire non. Un id d'une base seule (`ArchivedView`) et son
/// id dans `Archives` à l'indice 0 sont le même nombre : la base 0 se lit sans traduction.
pub type GlobalId = u64;

/// Les bits de l'id dans sa base ; au-dessus, l'indice de la base.
pub const BASE_SHIFT: u32 = 40;

/// compose — Exemple : `compose(3, 57)` vaut `3 << 40 | 57`. Ce qu'elle fait : `(base as u64) << BASE_SHIFT | id as u64`.
pub fn compose(base_index: usize, node_id: NodeId) -> GlobalId {
    (base_index as u64) << BASE_SHIFT | node_id as u64
}

/// decompose — Exemple : `decompose(3 << 40 | 57)` vaut `(3, 57)`. Ce qu'elle fait : l'indice par décalage, l'id par masque.
pub fn decompose(global_id: GlobalId) -> (usize, NodeId) {
    ((global_id >> BASE_SHIFT) as usize, (global_id & ((1 << BASE_SHIFT) - 1)) as NodeId)
}

/// Plusieurs archives lues comme une seule base. Les ids sont des `GlobalId` ; chaque lecture s'adresse à la base de l'id.
///
/// Le VOCABULAIRE (les rôles, les natures, les valeurs de portée : la table 0 de chaque base) est partagé PAR LE NOM : le rôle « agent »
/// a l'id 70 dans la base 0 et 65 dans la base 3 (les rôles se créent à l'ingestion, dans l'ordre rencontré) ; dans `Archives`, il a
/// UN id, celui de la première base qui le connaît (70), et `links_typed` d'un nœud de la base 3 rend 70, pas `3 << 40 | 65`. Sans cette
/// traduction, le marcheur de Cortex (qui apprend un trait par rôle) verrait seize rôles « agent ». Un rôle que seule la base 3 connaît
/// garde son id composé `3 << 40 | id`. Les notions des textes (« paris ») ne sont pas réunies : « paris » de la base 0 et « paris » de
/// la base 3 sont deux ids ; `ids(text)` et `twins(id)` les donnent tous.
pub struct Archives {
    views: Vec<ArchivedView>,
    /// Par base : l'id local d'un nœud du vocabulaire → son id global (par le nom).
    vocabulary_to_global: Vec<FxHashMap<NodeId, GlobalId>>,
    /// Par base : un id global du vocabulaire → l'id local dans cette base ; absent si la base ne connaît pas ce nom.
    vocabulary_to_local: Vec<FxHashMap<GlobalId, NodeId>>,
}

impl Archives {
    /// open — À quoi ça sert : ouvrir plusieurs bases sauvées, sans en charger aucune, et accorder leurs vocabulaires par le nom.
    /// Exemple : `Archives::open(&[p0, p1])` ; `vocabulary_id("agent")` rend l'id d'agent dans la base 0, et un `links_typed` d'un nœud de
    /// la base 1 rend ce même id pour ses liens agent. Une liste vide est refusée (`Corrupt`).
    /// Ce qu'elle fait : ouvre chaque chemin par `ArchivedView::open` ; puis, base par base, pour chaque étiquette de la table 0 (le
    /// vocabulaire) et sa première notion : si le nom a déjà un id global (une base précédente), l'associe ; sinon l'id global est
    /// `compose(base, id)` et le nom est inscrit. Les 55 réservés ont les mêmes ids partout : leur id global est leur id.
    pub fn open<P: AsRef<Path>>(paths: &[P]) -> Result<Archives, TakalayaError> {
        if paths.is_empty() {
            return Err(TakalayaError::Corrupt("aucune archive".into()));
        }
        let views: Vec<ArchivedView> = paths.iter().map(|path| ArchivedView::open(path.as_ref())).collect::<Result<_, _>>()?;
        let mut name_to_global: FxHashMap<String, GlobalId> = FxHashMap::default();
        let mut vocabulary_to_global = Vec::with_capacity(views.len());
        let mut vocabulary_to_local = Vec::with_capacity(views.len());
        for (base_index, view) in views.iter().enumerate() {
            let mut to_global: FxHashMap<NodeId, GlobalId> = FxHashMap::default();
            let mut to_local: FxHashMap<GlobalId, NodeId> = FxHashMap::default();
            if let Some(vocabulary) = view.symbols().langs.get(VOCABULARY as usize) {
                for label in vocabulary.labels.iter() {
                    let Some(entry) = label.denotes.first() else { continue };
                    let local_id = entry.0.to_native();
                    let global_id = *name_to_global.entry(label.text.to_string()).or_insert_with(|| compose(base_index, local_id));
                    to_global.entry(local_id).or_insert(global_id);
                    to_local.entry(global_id).or_insert(local_id);
                }
            }
            vocabulary_to_global.push(to_global);
            vocabulary_to_local.push(to_local);
        }
        Ok(Archives { views, vocabulary_to_global, vocabulary_to_local })
    }

    /// base_count — Exemple : 2 après `open(&[p0, p1])`. Ce qu'elle fait : `self.views.len()`.
    pub fn base_count(&self) -> usize {
        self.views.len()
    }

    /// view — Exemple : `view(1)` est l'archive du second chemin. Ce qu'elle fait : `self.views.get(base_index)`.
    pub fn view(&self, base_index: usize) -> Option<&ArchivedView> {
        self.views.get(base_index)
    }

    /// allocated_in — Exemple : `allocated_in(0)` rend 61 pour une base de cinq mots. Ce qu'elle fait : `view(base)?.allocated()`.
    pub fn allocated_in(&self, base_index: usize) -> Option<u32> {
        self.views.get(base_index).map(ArchivedView::allocated)
    }

    /// globalize — À quoi ça sert : l'id global d'un id local : par le nom s'il est du vocabulaire, sinon composé.
    /// Exemple : dans la base 3, le rôle agent (65) rend 70 ; la notion paris (900) rend `3 << 40 | 900`.
    /// Ce qu'elle fait : `vocabulary_to_global[base].get(&id)`, sinon `compose(base, id)`.
    pub(crate) fn globalize(&self, base_index: usize, node_id: NodeId) -> GlobalId {
        self.vocabulary_to_global[base_index].get(&node_id).copied().unwrap_or_else(|| compose(base_index, node_id))
    }

    /// localize — À quoi ça sert : l'id d'un id global DANS une base donnée : par le nom s'il est du vocabulaire, sinon seulement s'il
    /// vient de cette base.
    /// Exemple : `localize(3, 70)` rend 65 (agent) ; `localize(3, 3 << 40 | 900)` rend 900 ; `localize(3, 0 << 40 | 900)` rend rien :
    /// un nœud de la base 0 n'existe pas dans la base 3.
    /// Ce qu'elle fait : `vocabulary_to_local[base].get(&id)`, sinon `decompose` et la garde sur l'indice.
    pub(crate) fn localize(&self, base_index: usize, global_id: GlobalId) -> Option<NodeId> {
        if let Some(&local_id) = self.vocabulary_to_local[base_index].get(&global_id) {
            return Some(local_id);
        }
        let (home_index, local_id) = decompose(global_id);
        (home_index == base_index).then_some(local_id)
    }

    /// home — À quoi ça sert : la base d'un id global et son id local là-bas : là où chaque lecture s'adresse.
    /// Exemple : `home(3 << 40 | 900)` rend (la vue 3, 900) ; un indice au-delà des bases rend rien.
    /// Ce qu'elle fait : `decompose`, puis la vue à cet indice.
    pub(crate) fn home(&self, global_id: GlobalId) -> Option<(usize, &ArchivedView, NodeId)> {
        let (base_index, local_id) = decompose(global_id);
        self.views.get(base_index).map(|view| (base_index, view, local_id))
    }

    /// pairs — Ce qu'elle fait : chaque (id local, compte) d'une base en (id global, compte) ; le tri de la base est conservé.
    fn pairs(&self, base_index: usize, pairs: Vec<(NodeId, Count)>) -> Vec<(GlobalId, Count)> {
        pairs.into_iter().map(|(node_id, count)| (self.globalize(base_index, node_id), count)).collect()
    }

    /// scored — Ce qu'elle fait : la même traduction pour des (id, score).
    fn scored(&self, base_index: usize, pairs: Vec<(NodeId, f32)>) -> Vec<(GlobalId, f32)> {
        pairs.into_iter().map(|(node_id, score)| (self.globalize(base_index, node_id), score)).collect()
    }

    /// ids_of — Ce qu'elle fait : des ids locaux d'une base en ids globaux.
    fn ids_of(&self, base_index: usize, node_ids: Vec<NodeId>) -> Vec<GlobalId> {
        node_ids.into_iter().map(|node_id| self.globalize(base_index, node_id)).collect()
    }

    /// local_parts — Ce qu'elle fait : des (rôle global, partie globale) en (rôle local, partie locale) dans une base ; rien si l'un des
    /// deux n'existe pas dans cette base.
    fn local_parts(&self, base_index: usize, parts: &[(GlobalId, GlobalId)]) -> Option<Vec<(NodeId, NodeId)>> {
        parts.iter().map(|&(role_id, part_id)| Some((self.localize(base_index, role_id)?, self.localize(base_index, part_id)?))).collect()
    }

    // ════ résoudre ════

    /// id — À quoi ça sert : l'id d'un mot de la langue des textes : la PREMIÈRE base qui le connaît.
    /// Exemple : « paris » connu des bases 0 et 3 rend l'id de la base 0 ; un mot inconnu de toutes rend rien.
    /// Ce qu'elle fait : `ids(text).first()`.
    pub fn id(&self, text: &str) -> Option<GlobalId> {
        self.views.iter().enumerate().find_map(|(base_index, view)| view.id(text).map(|node_id| compose(base_index, node_id)))
    }

    /// ids — Exemple : « paris » connu des bases 0 et 3 rend `[0 << 40 | 57, 3 << 40 | 900]`. Ce qu'elle fait : `id` dans chaque base, dans
    /// l'ordre des bases.
    pub fn ids(&self, text: &str) -> Vec<GlobalId> {
        self.views.iter().enumerate().filter_map(|(base_index, view)| view.id(text).map(|node_id| compose(base_index, node_id))).collect()
    }

    /// twins — À quoi ça sert : la même notion (le même nom dans la langue des textes) dans les AUTRES bases : le pont du marcheur
    /// d'une base à l'autre.
    /// Exemple : `twins(0 << 40 | paris)` rend `[3 << 40 | 900]` si seule la base 3 connaît aussi « paris » ; un composé rend `[]`.
    /// Ce qu'elle fait : le nom dans sa base (`name_in` dans la langue des textes), puis `ids(nom)` sans l'id lui-même.
    pub fn twins(&self, global_id: GlobalId) -> Vec<GlobalId> {
        let Some((_, view, local_id)) = self.home(global_id) else { return Vec::new() };
        let Some(name) = view.name_in_id(local_id, view.text_lang_id()) else { return Vec::new() };
        self.ids(name).into_iter().filter(|&twin_id| twin_id != global_id).collect()
    }

    /// vocabulary_id — Exemple : `vocabulary_id("agent")` rend l'id global d'agent (celui de la première base qui le connaît).
    /// Ce qu'elle fait : dans chaque base, `vocabulary_id`, globalisé ; le premier trouvé.
    pub fn vocabulary_id(&self, name: &str) -> Option<GlobalId> {
        self.views.iter().enumerate().find_map(|(base_index, view)| view.vocabulary_id(name).map(|node_id| self.globalize(base_index, node_id)))
    }

    /// role — Exemple : `role("agent")` rend l'id global d'agent ; `role("verbe")` rend rien (pas un rôle). Ce qu'elle fait : `role` dans
    /// chaque base, globalisé ; le premier trouvé.
    pub fn role(&self, name: &str) -> Option<GlobalId> {
        self.views.iter().enumerate().find_map(|(base_index, view)| view.role(name).map(|node_id| self.globalize(base_index, node_id)))
    }

    /// root_calques — Exemple (D134) : les calques sans parent de chaque base, en ids globaux. Ce qu'elle fait : l'union des
    /// `root_calques()` de chaque base, globalisés (un schéma nommé dans le vocabulaire est le même id partout), triée, sans doublon.
    pub fn root_calques(&self) -> Vec<GlobalId> {
        let mut root_ids: Vec<GlobalId> =
            self.views.iter().enumerate().flat_map(|(base_index, view)| self.ids_of(base_index, view.root_calques())).collect();
        root_ids.sort_unstable();
        root_ids.dedup();
        root_ids
    }

    /// render_rules — Exemple (D133) : la ligne d'un fait de la base 1, écrite par les gabarits de la base 1. Ce qu'elle fait :
    /// `ArchivedView::render_rules` dans la base de l'id (`home`) ; un id hors des bases rend `NoText` (son id local).
    pub fn render_rules(&self, global_id: GlobalId) -> Result<String, TakalayaError> {
        let (_, view, node_id) = self.home(global_id).ok_or(TakalayaError::NoText(decompose(global_id).1))?;
        view.render_rules(node_id)
    }

    /// roles — Exemple : les 23 rôles réservés, puis chaque rôle du run une seule fois (par le nom), triés. Ce qu'elle fait : l'union des
    /// `roles()` de chaque base, globalisés, triée, sans doublon.
    pub fn roles(&self) -> Vec<GlobalId> {
        self.members(ROLE as GlobalId)
    }

    /// members — Ce qu'elle fait : l'union des `members(nature)` de chaque base (la nature traduite dans chacune), globalisée, triée,
    /// sans doublon.
    pub fn members(&self, nature_id: GlobalId) -> Vec<GlobalId> {
        let mut members: Vec<GlobalId> = self
            .views
            .iter()
            .enumerate()
            .filter_map(|(base_index, view)| Some(self.ids_of(base_index, view.members(self.localize(base_index, nature_id)?))))
            .flatten()
            .collect();
        members.sort_unstable();
        members.dedup();
        members
    }

    /// name — Exemple : `name(3 << 40 | 900)` rend « paris ». Ce qu'elle fait : `name` dans la base de l'id.
    pub fn name(&self, global_id: GlobalId) -> Option<&str> {
        let (_, view, local_id) = self.home(global_id)?;
        view.name(local_id)
    }

    /// name_in — Ce qu'elle fait : `name_in` dans la base de l'id.
    pub fn name_in(&self, global_id: GlobalId, lang_name: &str) -> Option<&str> {
        let (_, view, local_id) = self.home(global_id)?;
        view.name_in(local_id, lang_name)
    }

    /// render — Ce qu'elle fait : `render` dans la base de l'id ; un id hors des bases rend « #id ».
    pub fn render(&self, global_id: GlobalId) -> String {
        match self.home(global_id) {
            Some((_, view, local_id)) => view.render(local_id),
            None => format!("#{global_id}"),
        }
    }

    /// text_lang — Ce qu'elle fait : la langue des textes de la base 0.
    pub fn text_lang(&self) -> &str {
        self.views[0].text_lang()
    }

    /// families — Ce qu'elle fait : les familles de la base 0 (toutes les bases d'un même corpus en ont les mêmes).
    pub fn families(&self) -> Families {
        self.views[0].families()
    }

    /// notion_count — Ce qu'elle fait : la somme des `notion_count` des bases (une notion présente dans deux bases compte deux fois).
    pub fn notion_count(&self) -> usize {
        self.views.iter().map(ArchivedView::notion_count).sum()
    }

    // ════ lire : chaque lecture s'adresse à la base de l'id ════

    /// is — Ce qu'elle fait : `is` dans la base de l'id, la nature traduite ; faux si la base ne connaît pas la nature.
    pub fn is(&self, global_id: GlobalId, nature_id: GlobalId) -> bool {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return false };
        self.localize(base_index, nature_id).is_some_and(|nature_node_id| view.is(local_id, nature_node_id))
    }

    /// is_compound — Ce qu'elle fait : `is_compound` dans la base de l'id.
    pub fn is_compound(&self, global_id: GlobalId) -> bool {
        self.home(global_id).is_some_and(|(_, view, local_id)| view.is_compound(local_id))
    }

    /// head — Ce qu'elle fait : `head` dans la base de l'id, globalisé.
    pub fn head(&self, global_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, local_id) = self.home(global_id)?;
        view.head(local_id).map(|head_node_id| self.globalize(base_index, head_node_id))
    }

    /// parts — Exemple : `parts(3 << 40 | e)` rend `[(agent, 3 << 40 | army), (patient, 3 << 40 | dam)]` avec `agent` l'id global du rôle.
    /// Ce qu'elle fait : `parts` dans la base de l'id, rôles et parties globalisés.
    pub fn parts(&self, global_id: GlobalId) -> Vec<(GlobalId, GlobalId)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        view.parts(local_id).into_iter().map(|(role_node_id, part_node_id)| (self.globalize(base_index, role_node_id), self.globalize(base_index, part_node_id))).collect()
    }

    /// part — Ce qu'elle fait : `part` dans la base du composé, le rôle traduit, la partie globalisée.
    pub fn part(&self, global_id: GlobalId, role_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, local_id) = self.home(global_id)?;
        view.part(local_id, self.localize(base_index, role_id)?).map(|part_node_id| self.globalize(base_index, part_node_id))
    }

    /// compound_count — Ce qu'elle fait : `compound_count` dans la base de l'id.
    pub fn compound_count(&self, global_id: GlobalId) -> Option<Count> {
        let (_, view, local_id) = self.home(global_id)?;
        view.compound_count(local_id)
    }

    /// numeric — Ce qu'elle fait : `numeric` dans la base de l'id.
    pub fn numeric(&self, global_id: GlobalId) -> Option<f64> {
        let (_, view, local_id) = self.home(global_id)?;
        view.numeric(local_id)
    }

    /// provenance — Ce qu'elle fait : `provenance` dans la base de l'id, globalisée (les documents sont des notions de cette base).
    pub fn provenance(&self, global_id: GlobalId) -> Vec<GlobalId> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.ids_of(base_index, view.provenance(local_id))
    }

    /// occurrences_all — Ce qu'elle fait : `occurrences_all` dans la base de l'id, globalisé.
    pub fn occurrences_all(&self, global_id: GlobalId) -> Vec<GlobalId> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.ids_of(base_index, view.occurrences_all(local_id))
    }

    /// occurrences — Ce qu'elle fait : `occurrences` dans la base de l'id, le rôle traduit.
    pub fn occurrences(&self, global_id: GlobalId, role_id: GlobalId) -> Vec<GlobalId> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        let Some(role_node_id) = self.localize(base_index, role_id) else { return Vec::new() };
        self.ids_of(base_index, view.occurrences(local_id, role_node_id))
    }

    /// links_typed — Exemple : `links_typed(3 << 40 | army)` rend `[(agent, 3 << 40 | build, 3), …]`, `agent` étant l'id global du rôle.
    /// Ce qu'elle fait : `links_typed` dans la base de l'id, rôles et cibles globalisés ; le tri de la base est conservé.
    pub fn links_typed(&self, global_id: GlobalId) -> Vec<(GlobalId, GlobalId, Count)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        view.links_typed(local_id)
            .into_iter()
            .map(|(role_node_id, target_node_id, count)| (self.globalize(base_index, role_node_id), self.globalize(base_index, target_node_id), count))
            .collect()
    }

    /// links — Ce qu'elle fait : `links` dans la base de l'id, le rôle traduit (rien si la base ne le connaît pas), cibles globalisées.
    pub fn links(&self, global_id: GlobalId, role_id: GlobalId) -> Vec<(GlobalId, Count)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        let Some(role_node_id) = self.localize(base_index, role_id) else { return Vec::new() };
        self.pairs(base_index, view.links(local_id, role_node_id))
    }

    /// links_all — Ce qu'elle fait : `links_all` dans la base de l'id, globalisé.
    pub fn links_all(&self, global_id: GlobalId) -> Vec<(GlobalId, Count)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.pairs(base_index, view.links_all(local_id))
    }

    /// sources_all — Ce qu'elle fait : `sources_all` dans la base de l'id, globalisé.
    pub fn sources_all(&self, global_id: GlobalId) -> Vec<(GlobalId, Count)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.pairs(base_index, view.sources_all(local_id))
    }

    /// sources_all_top — Ce qu'elle fait (D95) : `sources_all_top` dans la base de l'id, globalisé.
    pub fn sources_all_top(&self, global_id: GlobalId, limit: usize) -> Vec<(GlobalId, Count)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.pairs(base_index, view.sources_all_top(local_id, limit))
    }

    /// links_pmi — Ce qu'elle fait : `links_pmi` dans la base de l'id, globalisé.
    pub fn links_pmi(&self, global_id: GlobalId) -> Vec<(GlobalId, f32)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.scored(base_index, view.links_pmi(local_id))
    }

    /// links_lmi — Ce qu'elle fait : `links_lmi` dans la base de l'id, globalisé.
    pub fn links_lmi(&self, global_id: GlobalId) -> Vec<(GlobalId, f32)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.scored(base_index, view.links_lmi(local_id))
    }

    /// closests — Ce qu'elle fait : `closests` dans la base de l'id, globalisé.
    pub fn closests(&self, global_id: GlobalId) -> Vec<(GlobalId, f32)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.scored(base_index, view.closests(local_id))
    }

    /// closests_top — Ce qu'elle fait (D95) : `closests_top` dans la base de l'id, globalisé.
    pub fn closests_top(&self, global_id: GlobalId, k: usize) -> Vec<(GlobalId, f32)> {
        let Some((base_index, view, local_id)) = self.home(global_id) else { return Vec::new() };
        self.scored(base_index, view.closests_top(local_id, k))
    }

    /// weight — Ce qu'elle fait : dans la base de la source, le rôle et la cible traduits (rien si l'un des deux n'y existe pas), `weight`.
    pub fn weight(&self, source_id: GlobalId, role_id: GlobalId, target_id: GlobalId) -> Option<Count> {
        let (base_index, view, source_node_id) = self.home(source_id)?;
        view.weight(source_node_id, self.localize(base_index, role_id)?, self.localize(base_index, target_id)?)
    }

    /// weight_all — Ce qu'elle fait : dans la base de la source, la cible traduite, `weight_all`.
    pub fn weight_all(&self, source_id: GlobalId, target_id: GlobalId) -> Option<Count> {
        let (base_index, view, source_node_id) = self.home(source_id)?;
        view.weight_all(source_node_id, self.localize(base_index, target_id)?)
    }

    /// pmi — Ce qu'elle fait : dans la base de la source, le rôle et la cible traduits, `pmi`.
    pub fn pmi(&self, source_id: GlobalId, role_id: GlobalId, target_id: GlobalId) -> Option<PMI> {
        let (base_index, view, source_node_id) = self.home(source_id)?;
        view.pmi(source_node_id, self.localize(base_index, role_id)?, self.localize(base_index, target_id)?)
    }

    /// matching — Ce qu'elle fait : la base est celle de la tête, sinon de la première partie (rien sans l'une ni l'autre) ; les rôles,
    /// parties, interdits et natures traduits dans cette base (une partie étrangère à la base : liste vide) ; `matching`, globalisé.
    pub fn matching(&self, head_id: Option<GlobalId>, parts: &[(GlobalId, GlobalId)], forbidden: &[(GlobalId, GlobalId)], natures: &[GlobalId]) -> Vec<GlobalId> {
        let Some(anchor_id) = head_id.or_else(|| parts.first().map(|&(_, part_id)| part_id)) else { return Vec::new() };
        let Some((base_index, view, _)) = self.home(anchor_id) else { return Vec::new() };
        let head_node_id = match head_id {
            None => None,
            Some(head_id) => match self.localize(base_index, head_id) {
                Some(head_node_id) => Some(head_node_id),
                None => return Vec::new(),
            },
        };
        let (Some(parts), Some(forbidden)) = (self.local_parts(base_index, parts), self.local_parts(base_index, forbidden)) else { return Vec::new() };
        let Some(natures) = natures.iter().map(|&nature_id| self.localize(base_index, nature_id)).collect::<Option<Vec<NodeId>>>() else { return Vec::new() };
        self.ids_of(base_index, view.matching(head_node_id, &parts, &forbidden, &natures))
    }

    /// find — Ce qu'elle fait : dans la base de la tête, les parties traduites, `find`, globalisé.
    pub fn find(&self, head_id: GlobalId, parts: &[(GlobalId, GlobalId)]) -> Option<GlobalId> {
        let (base_index, view, head_node_id) = self.home(head_id)?;
        view.find(head_node_id, &self.local_parts(base_index, parts)?).map(|compound_node_id| self.globalize(base_index, compound_node_id))
    }
}

// ═══════════════════════════════════ D137 : les lectures de calque sur plusieurs archives ═══════════════════════════════════

/// Les index des formes de plusieurs archives (D138 sur `Archives`) : un `FormIndex` par base, lus avec des ids globaux. Les clés sont
/// comparables d'une base à l'autre (l'empreinte des noms, pas des ids) : `nodes_of_form(clé)` rend les composés de TOUTES les bases.
pub struct FormIndexes {
    indexes: Vec<crate::form::FormIndex>,
}

impl FormIndexes {
    /// open — Exemple : `FormIndexes::open(&["a.rkyv.formes", "b.rkyv.formes"])`, dans l'ordre des bases de `Archives::open`. Ce qu'elle
    /// fait : `FormIndex::open` sur chaque chemin.
    pub fn open<P: AsRef<Path>>(paths: &[P]) -> Result<FormIndexes, TakalayaError> {
        Ok(FormIndexes { indexes: paths.iter().map(|path| crate::form::FormIndex::open(path.as_ref())).collect::<Result<_, _>>()? })
    }
    /// save — Ce qu'elle fait : chaque index dans le chemin de même indice ; refuse (`Corrupt`) un nombre de chemins différent.
    pub fn save<P: AsRef<Path>>(&self, paths: &[P]) -> Result<(), TakalayaError> {
        if paths.len() != self.indexes.len() {
            return Err(TakalayaError::Corrupt(format!("{} chemins pour {} index", paths.len(), self.indexes.len())));
        }
        self.indexes.iter().zip(paths).try_for_each(|(index, path)| index.save(path.as_ref()))
    }
    /// base_count — Ce qu'elle fait : le nombre d'index.
    pub fn base_count(&self) -> usize {
        self.indexes.len()
    }
    /// len — Ce qu'elle fait : le nombre de composés indexés, toutes bases.
    pub fn len(&self) -> usize {
        self.indexes.iter().map(crate::form::FormIndex::len).sum()
    }
    /// is_empty — Ce qu'elle fait : `len() == 0`.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// index — Ce qu'elle fait : l'index d'une base.
    pub fn index(&self, base_index: usize) -> Option<&crate::form::FormIndex> {
        self.indexes.get(base_index)
    }
    /// key_of — Exemple : `key_of(3 << 40 | appel)` rend la clé rangée par l'index de la base 3. Ce qu'elle fait : `decompose`, puis
    /// `FormIndex::key_of`.
    pub fn key_of(&self, global_id: GlobalId) -> Option<u64> {
        let (base_index, node_id) = decompose(global_id);
        self.indexes.get(base_index)?.key_of(node_id)
    }
    /// nodes_of_form — Exemple : `nodes_of_form(clé, Some(20))` rend jusqu'à 20 composés de cette forme, base par base dans l'ordre des
    /// bases, par id croissant dans chacune. Ce qu'elle fait : la plage dans chaque index, composée, tronquée.
    pub fn nodes_of_form(&self, key: u64, limit: Option<usize>) -> Vec<GlobalId> {
        let mut found: Vec<GlobalId> = Vec::new();
        for (base_index, index) in self.indexes.iter().enumerate() {
            let remaining = limit.map(|limit| limit.saturating_sub(found.len()));
            if remaining == Some(0) {
                break;
            }
            found.extend(index.nodes_of_form(key, remaining).into_iter().map(|node_id| compose(base_index, node_id)));
        }
        found
    }
    /// count_of_form — Ce qu'elle fait : la somme des plages.
    pub fn count_of_form(&self, key: u64) -> usize {
        self.indexes.iter().map(|index| index.count_of_form(key)).sum()
    }
}

impl Archives {
    /// localize_entry — À quoi ça sert : l'id local d'un id global DANS une base, y compris pour une entrée de schéma (un rôle `fonction`,
    /// un type `appel`, un rang `argument#1`) : ces noms sont liés DANS le calque du schéma (D76), pas dans la table 0 de la base, donc
    /// `localize` ne les connaît que dans leur base d'origine. Un rôle de la base 0 passé pour lire la base 3 est traduit PAR SON NOM.
    /// Exemple : `localize_entry(3, 0 << 40 | fonction)` rend l'id du rôle `fonction` du schéma `schéma:python` de la base 3.
    /// Ce qu'elle fait : `localize` ; sinon le nom de l'entrée dans le vocabulaire, sa nature (`rôle` ou `type`), le schéma racine de son
    /// chemin ; dans la base visée, le calque racine de même nom, puis `schema_entry(schéma, nom, nature)`.
    pub(crate) fn localize_entry(&self, base_index: usize, global_id: GlobalId) -> Option<NodeId> {
        if let Some(local_id) = self.localize(base_index, global_id) {
            return Some(local_id);
        }
        let (_, home_view, home_id) = self.home(global_id)?;
        let name = home_view.name_in_id(home_id, VOCABULARY)?;
        let nature_node_id = if home_view.is(home_id, ROLE) {
            ROLE
        } else if home_view.is(home_id, TYPE) {
            TYPE
        } else {
            return None;
        };
        let path = home_view.calque_path(home_id);
        let schema_name = home_view.name(*path.last().filter(|_| path.len() >= 2)?)?;
        let target_view = self.views.get(base_index)?;
        let schema_node_id = target_view.root_calques().into_iter().find(|&root_id| target_view.name(root_id) == Some(schema_name))?;
        target_view.schema_entry(schema_node_id, name, nature_node_id)
    }

    /// calque_parent — Exemple : `calque_parent(3 << 40 | est_date)` rend `Some(3 << 40 | dates)`. Ce qu'elle fait : dans la base de
    /// l'id, globalisé.
    pub fn calque_parent(&self, global_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, node_id) = self.home(global_id)?;
        view.calque_parent(node_id).map(|parent_id| self.globalize(base_index, parent_id))
    }

    /// calque_path — Exemple : `[3 << 40 | est_date, 3 << 40 | dates, 3 << 40 | poc]` ; un id hors des bases rend `[]`. Ce qu'elle fait :
    /// `calque_path` dans la base de l'id, globalisé.
    pub fn calque_path(&self, global_id: GlobalId) -> Vec<GlobalId> {
        let Some((base_index, view, node_id)) = self.home(global_id) else { return Vec::new() };
        self.ids_of(base_index, view.calque_path(node_id))
    }

    /// calque_type — Exemple : `Some(3 << 40 | fonction)` : le type garde l'id de SA base (une entrée de schéma n'est pas dans la table 0 ;
    /// comparer les types de deux bases se fait par `name`). Ce qu'elle fait : `calque_type` dans la base de l'id, globalisé.
    pub fn calque_type(&self, global_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, node_id) = self.home(global_id)?;
        view.calque_type(node_id).map(|type_id| self.globalize(base_index, type_id))
    }

    /// calque_members — Exemple : `calque_members(3 << 40 | dates, Some(0 << 40 | fonction))` : le type de la base 0 est traduit par son
    /// nom dans la base 3. Ce qu'elle fait : le type par `localize_entry` (un type inconnu de cette base : `[]`), puis `calque_members`.
    pub fn calque_members(&self, calque_id: GlobalId, type_id: Option<GlobalId>) -> Vec<GlobalId> {
        let Some((base_index, view, calque_node_id)) = self.home(calque_id) else { return Vec::new() };
        let type_node_id = match type_id {
            None => None,
            Some(type_id) => match self.localize_entry(base_index, type_id) {
                Some(type_node_id) => Some(type_node_id),
                None => return Vec::new(),
            },
        };
        self.ids_of(base_index, view.calque_members(calque_node_id, type_node_id))
    }

    /// is_in_calque — Exemple (D141) : `is_in_calque(3 << 40 | appel, 3 << 40 | stdlib)` vrai ; deux ids de bases différentes : faux.
    /// Ce qu'elle fait : même base, puis `is_in_calque`.
    pub fn is_in_calque(&self, global_id: GlobalId, calque_id: GlobalId) -> bool {
        let (Some((base_index, view, node_id)), Some((calque_base_index, _, calque_node_id))) = (self.home(global_id), self.home(calque_id)) else {
            return false;
        };
        base_index == calque_base_index && view.is_in_calque(node_id, calque_node_id)
    }

    /// in_calque_many — Exemple (D141) : `in_calque_many(&[a, b, c], stdlib)` rend un verdict par nœud ; un nœud d'une autre base : faux.
    /// Ce qu'elle fait : les nœuds de la base du calque, jugés ensemble par `ArchivedView::in_calque_many` ; les autres faux.
    pub fn in_calque_many(&self, global_ids: &[GlobalId], calque_id: GlobalId) -> Vec<bool> {
        let Some((calque_base_index, view, calque_node_id)) = self.home(calque_id) else { return vec![false; global_ids.len()] };
        let same_base: Vec<NodeId> = global_ids.iter().filter_map(|&global_id| self.localize(calque_base_index, global_id)).collect();
        let mut verdicts = view.in_calque_many(&same_base, calque_node_id).into_iter();
        global_ids
            .iter()
            .map(|&global_id| match self.localize(calque_base_index, global_id) {
                Some(_) => verdicts.next().unwrap_or(false),
                None => false,
            })
            .collect()
    }

    /// resolve_name — Exemple : `resolve_name("logging", 3 << 40 | stdlib)` rend le fichier `logging/__init__.py` de la base 3. Ce qu'elle
    /// fait : `resolve_name` dans la base du calque de départ, globalisé.
    pub fn resolve_name(&self, text: &str, from_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, from_node_id) = self.home(from_id)?;
        view.resolve_name(text, from_node_id).map(|node_id| self.globalize(base_index, node_id))
    }

    /// resolve_name_in — Ce qu'elle fait : `resolve_name_in` dans la base du calque de départ ; un départ hors des bases rend `Ok(None)`.
    pub fn resolve_name_in(&self, lang_name: &str, text: &str, from_id: GlobalId) -> Result<Option<GlobalId>, TakalayaError> {
        let Some((base_index, view, from_node_id)) = self.home(from_id) else { return Ok(None) };
        Ok(view.resolve_name_in(lang_name, text, from_node_id)?.map(|node_id| self.globalize(base_index, node_id)))
    }

    /// resolve_name_as — Exemple : `resolve_name_as("vocabulaire", "fonction", 3 << 40 | schéma, rôle)` rend le rôle de la base 3. Ce
    /// qu'elle fait : la nature traduite dans la base du départ (`localize_entry`), puis `resolve_name_as`, globalisé.
    pub fn resolve_name_as(&self, lang_name: &str, text: &str, from_id: GlobalId, nature_id: GlobalId) -> Option<GlobalId> {
        let (base_index, view, from_node_id) = self.home(from_id)?;
        let nature_node_id = self.localize_entry(base_index, nature_id)?;
        view.resolve_name_as(lang_name, text, from_node_id, nature_node_id).map(|node_id| self.globalize(base_index, node_id))
    }

    /// denotations_in — Exemple : `denotations_in("en", "getLogger")` rend les (calque, nœud) de TOUTES les bases, globalisés, triés.
    /// Ce qu'elle fait : l'union des `denotations_in` de chaque base.
    pub fn denotations_in(&self, lang_name: &str, text: &str) -> Vec<(GlobalId, GlobalId)> {
        let mut entries: Vec<(GlobalId, GlobalId)> = self
            .views
            .iter()
            .enumerate()
            .flat_map(|(base_index, view)| {
                view.denotations_in(lang_name, text)
                    .into_iter()
                    .map(move |(calque_node_id, node_id)| (self.globalize(base_index, calque_node_id), self.globalize(base_index, node_id)))
            })
            .collect();
        entries.sort_unstable();
        entries
    }

    /// denotations — Ce qu'elle fait : `denotations_in` dans la langue des textes (celle de la base 0).
    pub fn denotations(&self, text: &str) -> Vec<(GlobalId, GlobalId)> {
        self.denotations_in(self.text_lang(), text)
    }

    /// search_words — Exemple (D139) : `search_words("logger", Some(10))` rend les dix premiers résultats de toutes les bases, dans
    /// l'ordre de `sort_hits` (nom court d'abord, puis nom, portée avant base, calque, nœud). Ce qu'elle fait : l'union des
    /// `search_words` de chaque base (chacune tronquée à la limite : au-delà, un résultat ne peut pas entrer), globalisée, retriée.
    pub fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<(Option<GlobalId>, GlobalId, String)> {
        let hits: Vec<(Option<GlobalId>, GlobalId, String)> = self
            .views
            .iter()
            .enumerate()
            .flat_map(|(base_index, view)| {
                view.search_words(word, limit).into_iter().map(move |(calque_node_id, node_id, text)| {
                    (calque_node_id.map(|calque_node_id| self.globalize(base_index, calque_node_id)), self.globalize(base_index, node_id), text)
                })
            })
            .collect();
        crate::form::sort_hits(hits, limit)
    }

    /// span — Exemple : `span(3 << 40 | littéral)` rend `Some((3 << 40 | dates, 13, 35))`. Ce qu'elle fait : `span` dans la base de l'id,
    /// le fichier globalisé.
    pub fn span(&self, global_id: GlobalId) -> Option<(GlobalId, u32, u32)> {
        let (base_index, view, node_id) = self.home(global_id)?;
        view.span(node_id).map(|(file_node_id, start, end)| (self.globalize(base_index, file_node_id), start, end))
    }

    /// span_line — Ce qu'elle fait : `span_line` dans la base de l'id.
    pub fn span_line(&self, global_id: GlobalId) -> Option<u32> {
        let (_, view, node_id) = self.home(global_id)?;
        view.span_line(node_id)
    }

    /// source — Ce qu'elle fait : `source` dans la base de l'id.
    pub fn source(&self, file_id: GlobalId) -> Option<&str> {
        let (_, view, node_id) = self.home(file_id)?;
        view.source(node_id)
    }

    /// render_node — Ce qu'elle fait (D133) : `render_node` dans la base de l'id ; un id hors des bases rend `NoText`.
    pub fn render_node(&self, global_id: GlobalId) -> Result<String, TakalayaError> {
        let (_, view, node_id) = self.home(global_id).ok_or(TakalayaError::NoText(decompose(global_id).1))?;
        view.render_node(node_id)
    }

    /// links_in_family — Exemple : `links_in_family(3 << 40 | fonction, structure, 0 << 40 | corps#1)` : le rôle de la base 0 est traduit
    /// par son nom dans la base 3. Ce qu'elle fait : le rôle par `localize_entry` (inconnu : `[]`), `links_in_family`, globalisé.
    pub fn links_in_family(&self, source_id: GlobalId, family: u8, role_id: GlobalId) -> Vec<(GlobalId, Count)> {
        let Some((base_index, view, source_node_id)) = self.home(source_id) else { return Vec::new() };
        let Some(role_node_id) = self.localize_entry(base_index, role_id) else { return Vec::new() };
        self.pairs(base_index, view.links_in_family(source_node_id, family, role_node_id))
    }

    /// sources_in_family — Ce qu'elle fait : comme `links_in_family`, dans le sens entrant.
    pub fn sources_in_family(&self, target_id: GlobalId, family: u8, role_id: GlobalId) -> Vec<GlobalId> {
        let Some((base_index, view, target_node_id)) = self.home(target_id) else { return Vec::new() };
        let Some(role_node_id) = self.localize_entry(base_index, role_id) else { return Vec::new() };
        self.ids_of(base_index, view.sources_in_family(target_node_id, family, role_node_id))
    }

    /// weight_in_family — Ce qu'elle fait : les trois ids dans la base de la source (rôle par le nom), `weight_in_family`.
    pub fn weight_in_family(&self, source_id: GlobalId, family: u8, role_id: GlobalId, target_id: GlobalId) -> Option<Count> {
        let (base_index, view, source_node_id) = self.home(source_id)?;
        let role_node_id = self.localize_entry(base_index, role_id)?;
        let target_node_id = self.localize(base_index, target_id)?;
        view.weight_in_family(source_node_id, family, role_node_id, target_node_id)
    }

    /// callers — Ce qu'elle fait : dans la base de la cible, le rôle par le nom, `callers`, globalisé.
    pub fn callers(&self, target_id: GlobalId, role_id: GlobalId) -> Vec<(GlobalId, Option<GlobalId>)> {
        let Some((base_index, view, target_node_id)) = self.home(target_id) else { return Vec::new() };
        let Some(role_node_id) = self.localize_entry(base_index, role_id) else { return Vec::new() };
        view.callers(target_node_id, role_node_id)
            .into_iter()
            .map(|(occurrence_node_id, calque_node_id)| {
                (self.globalize(base_index, occurrence_node_id), calque_node_id.map(|calque_node_id| self.globalize(base_index, calque_node_id)))
            })
            .collect()
    }

    /// visible_names — Ce qu'elle fait (D142) : `visible_names` dans la base du nœud de départ ; les sous-arbres exclus d'une autre base
    /// sont ignorés ; (nom, nœud global, calque global).
    pub fn visible_names(&self, from_id: GlobalId, excluded: &[GlobalId]) -> Vec<(String, GlobalId, GlobalId)> {
        let Some((base_index, view, from_node_id)) = self.home(from_id) else { return Vec::new() };
        let excluded: Vec<NodeId> = excluded.iter().filter_map(|&excluded_id| self.localize(base_index, excluded_id)).collect();
        view.visible_names(from_node_id, &excluded)
            .into_iter()
            .map(|(name, node_id, calque_node_id)| (name, self.globalize(base_index, node_id), self.globalize(base_index, calque_node_id)))
            .collect()
    }

    /// nodes_at — Ce qu'elle fait (D144) : `nodes_at` dans la base du fichier, globalisé.
    pub fn nodes_at(&self, file_id: GlobalId, start: u32, end: u32) -> Vec<GlobalId> {
        let Some((base_index, view, file_node_id)) = self.home(file_id) else { return Vec::new() };
        self.ids_of(base_index, view.nodes_at(file_node_id, start, end))
    }

    /// parts_ordered — Ce qu'elle fait (D140) : `parts_ordered` dans la base de l'id, globalisé.
    pub fn parts_ordered(&self, global_id: GlobalId) -> Vec<(GlobalId, GlobalId)> {
        let Some((base_index, view, node_id)) = self.home(global_id) else { return Vec::new() };
        view.parts_ordered(node_id).into_iter().map(|(role_node_id, part_node_id)| (self.globalize(base_index, role_node_id), self.globalize(base_index, part_node_id))).collect()
    }

    /// form_key — Ce qu'elle fait (D138) : les rôles fixés traduits par le nom dans la base de l'id (un rôle inconnu de cette base est
    /// ignoré : il n'y a aucune feuille de ce rôle à fixer), puis `form_key`.
    pub fn form_key(&self, global_id: GlobalId, fixed_roles: &[GlobalId]) -> Option<u64> {
        let (base_index, view, node_id) = self.home(global_id)?;
        let fixed: Vec<NodeId> = fixed_roles.iter().filter_map(|&role_id| self.localize_entry(base_index, role_id)).collect();
        view.form_key(node_id, &fixed)
    }

    /// form_leaves — Ce qu'elle fait (D138) : comme `form_key`, pour les feuilles, globalisées.
    pub fn form_leaves(&self, global_id: GlobalId, fixed_roles: &[GlobalId]) -> Vec<GlobalId> {
        let Some((base_index, view, node_id)) = self.home(global_id) else { return Vec::new() };
        let fixed: Vec<NodeId> = fixed_roles.iter().filter_map(|&role_id| self.localize_entry(base_index, role_id)).collect();
        self.ids_of(base_index, view.form_leaves(node_id, &fixed))
    }

    /// form_index — Exemple (D138) : `form_index(&[0 << 40 | contexte])` construit un index par base, le rôle traduit par son nom dans
    /// chacune. Ce qu'elle fait : `FormIndex::build` sur chaque base.
    pub fn form_index(&self, fixed_roles: &[GlobalId]) -> FormIndexes {
        FormIndexes {
            indexes: self
                .views
                .iter()
                .enumerate()
                .map(|(base_index, view)| {
                    let fixed: Vec<NodeId> = fixed_roles.iter().filter_map(|&role_id| self.localize_entry(base_index, role_id)).collect();
                    view.form_index(&fixed)
                })
                .collect(),
        }
    }
}

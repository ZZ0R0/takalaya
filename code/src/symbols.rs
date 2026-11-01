use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

use crate::{Count, LabelId, LangId, NodeId};

#[derive(Debug, Error, PartialEq)]
pub enum SymbolError {
    #[error("nom de notion vide")]
    EmptyName,
    /// Étape 11 (D65) : ce nom désigne déjà un autre nœud dans ce calque ; une portée ne rebat pas ses noms (append-only).
    #[error("le nom « {text} » désigne déjà #{existing} dans le calque #{calque}")]
    ScopeTaken { text: String, calque: NodeId, existing: NodeId },
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Label {
    pub text: Box<str>,
    pub denotes: Vec<(NodeId, Count)>,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Form {
    pub lemma_label_id: LabelId,
    pub traits: Vec<(u8, u8)>,
}

#[derive(Archive, Serialize, Deserialize, Default)]
pub struct Language {
    pub(crate) name: String,
    pub(crate) labels: Vec<Label>,
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) by_string: FxHashMap<Box<str>, LabelId>,
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) by_len: FxHashMap<usize, Vec<LabelId>>,
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) forms: FxHashMap<Box<str>, Vec<Form>>,
}

/// Agnostique (D55) : `new` ne crée AUCUNE langue — la façade crée ses tables, dans l'ordre qu'elle choisit.
#[derive(Archive, Serialize, Deserialize, Default)]
pub struct Symbols {
    pub(crate) langs: Vec<Language>,                                 // LangId = l'index, dans l'ordre de création
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>, // l'inverse : notion → ses étiquettes, toutes langues
    // ── étape 11 (D65) : la portée — une dénotation écrite DANS un calque, absente de `denotes` (la base ne la voit pas) ──
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) scoped: FxHashMap<(LangId, LabelId, NodeId), NodeId>, // (langue, étiquette, calque) → le nœud désigné
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) scoped_by_label: FxHashMap<(LangId, LabelId), Vec<(NodeId, NodeId)>>, // (langue, étiquette) → [(calque, nœud)]
    // ── D76 : les homonymes d'un calque — un nom qui y désigne PLUSIEURS nœuds (le type `paramètre` et le rôle `paramètre` d'un
    //    schéma, que la façade distingue par leur nature) ; la liste complète, le premier (celui de `scoped`) compris ──
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) scoped_homonyms: FxHashMap<(LangId, LabelId, NodeId), Vec<NodeId>>,
    // ── D142 : l'inverse par calque — calque → [(langue, étiquette, nœud)], dans l'ordre d'écriture ; ce que `visible_names` lit.
    //    Un index, pas une donnée (non sauvé : `Skip` ; refait à `load` par `rebuild_scoped_by_calque`, tenu à jour par chaque écriture).
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) scoped_by_calque: FxHashMap<NodeId, Vec<(LangId, LabelId, NodeId)>>,
}

/// levenshtein — À quoi ça sert : la distance d'édition entre deux chaînes : le nombre minimal de lettres à insérer, supprimer ou
/// remplacer.
/// Exemple : `levenshtein("chattes", "chatte") == 1`, `levenshtein("chattes", "chats") == 2`, `levenshtein("chattes", "chien") == 4`.
/// Ce qu'elle fait : la programmation dynamique classique, sur les caractères (pas les octets : « é » compte pour un), avec deux
/// lignes seulement au lieu de toute la matrice. La ligne précédente commence à 0, 1, 2… jusqu'à la longueur de la seconde chaîne.
/// Pour chaque caractère de la première chaîne, on construit la ligne courante : sa première case est l'index plus un ; chaque case
/// suivante est le minimum de trois valeurs : la case en diagonale de la ligne précédente plus le coût de substitution (0 si les deux
/// caractères sont égaux, 1 sinon), la case du dessus plus un, la case de gauche plus un. La ligne courante devient la précédente.
/// Le résultat est la dernière case de la dernière ligne.
pub fn levenshtein(left: &str, right: &str) -> usize {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let mut previous_row: Vec<usize> = (0..=right_chars.len()).collect();
    for (left_index, left_char) in left_chars.iter().enumerate() {
        let mut current_row = vec![left_index + 1];
        for (right_index, right_char) in right_chars.iter().enumerate() {
            let substitution_cost = if left_char == right_char { 0 } else { 1 };
            let diagonal = previous_row[right_index] + substitution_cost;
            let above = previous_row[right_index + 1] + 1;
            let left_cell = current_row[right_index] + 1;
            current_row.push(diagonal.min(above).min(left_cell));
        }
        previous_row = current_row;
    }
    previous_row[right_chars.len()]
}

impl Symbols {
    /// sorted_jobs — À quoi ça sert (D136) : les préparations des grandes tables de hachage des symboles, dans l'ordre où rkyv les écrit
    /// (par langue : `by_string`, `by_len`, `forms` ; puis `of_notion`, `scoped`, `scoped_by_label`, `scoped_homonyms`), pour le fil de
    /// préparation de `Takalaya::save`. Exemple : 2wiki-contextes → `by_string` (356 973 entrées) et `of_notion` (412 116) ; les petites
    /// tables n'y sont pas (`sorted::job` rend `None`).
    pub(crate) fn sorted_jobs<'a>(&'a self, jobs: &mut Vec<crate::sorted::Job<'a>>) {
        use crate::sorted::job;
        for lang in &self.langs {
            jobs.extend(job(&lang.by_string));
            jobs.extend(job(&lang.by_len));
            jobs.extend(job(&lang.forms));
        }
        jobs.extend(job(&self.of_notion));
        jobs.extend(job(&self.scoped));
        jobs.extend(job(&self.scoped_by_label));
        jobs.extend(job(&self.scoped_homonyms));
    }

    pub fn new() -> Self {
        Symbols::default()
    }

    pub fn lang_id(&self, lang_name: &str) -> Option<LangId> {
        Some(
            self.langs
                .iter()
                .position(|language| language.name == lang_name)? as LangId,
        )
    }

    pub fn lang_id_or_create(&mut self, lang_name: &str) -> LangId {
        let existing_id = self.lang_id(lang_name);
        if existing_id.is_none() {
            self.langs.push(Language {
                name: lang_name.to_string(),
                ..Default::default()
            })
        }
        existing_id.unwrap_or((self.langs.len() - 1) as LangId)
    }

    pub fn lang_name(&self, lang_id: LangId) -> &str {
        &self.langs[lang_id as usize].name
    }

    pub fn lang_of(&self, node_id: NodeId) -> Option<LangId> {
        Some(self.of_notion.get(&node_id)?.first()?.0)
    }

    pub fn bind(
        &mut self,
        lang_id: LangId,
        text: &str,
        node_id: NodeId,
    ) -> Result<LabelId, SymbolError> {
        let label_id = self.label_or_create(lang_id, text)?;
        self.denote(lang_id, label_id, node_id, 1);
        Ok(label_id)
    }

    /// label_or_create — À quoi ça sert (étape 11) : l'étiquette d'une chaîne dans une langue, créée sans rien dénoter si elle manque
    /// — le pas commun de `bind` (qui dénote ensuite dans la base) et de `denote_scoped` (qui dénote dans un calque).
    /// Exemple : `label_or_create(1, "b")` rend l'étiquette 7 la première fois, 7 ensuite ; `denotes_of(1, 7)` reste vide.
    /// Ce qu'elle fait : refuse la chaîne vide (`EmptyName`) ; rend l'étiquette de `by_string` si elle existe ; sinon pousse une
    /// `Label` neuve, sans dénotation, l'inscrit dans `by_string` et dans `by_len` (sa longueur en caractères), rend son numéro.
    pub fn label_or_create(&mut self, lang_id: LangId, text: &str) -> Result<LabelId, SymbolError> {
        if text.is_empty() {
            return Err(SymbolError::EmptyName);
        }
        let language = &mut self.langs[lang_id as usize];
        if let Some(label_id) = language.by_string.get(text).copied() {
            return Ok(label_id);
        }
        let new_label_id = language.labels.len() as LabelId;
        language.labels.push(Label { text: text.into(), denotes: Vec::new() });
        language.by_string.insert(text.into(), new_label_id);
        language.by_len.entry(text.chars().count()).or_default().push(new_label_id);
        Ok(new_label_id)
    }

    // ════ étape 11 : la portée (D65) ════

    /// denote_scoped — À quoi ça sert : écrire « dans ce calque, ce nom désigne ce nœud ». La base ne voit pas cette dénotation
    /// (`candidates`, `id_in` l'ignorent) ; le nom du nœud, si (`name`, `name_in` le rendent).
    /// Exemple : `denote_scoped(1, "b", calcul, 7001)` puis `scoped_get(1, label("b"), calcul)` rend `Some(7001)` ; le même appel
    /// encore ne change rien ; `denote_scoped(1, "b", calcul, 7002)` rend `Err(ScopeTaken { text: "b", calque: calcul, existing:
    /// 7001 })`.
    /// Ce qu'elle fait : 1. l'étiquette par `label_or_create` ; 2. si (langue, étiquette, calque) a déjà un nœud : `Ok` si c'est le
    /// même, `ScopeTaken` sinon ; 3. l'inscrit dans `scoped` et dans `scoped_by_label` ; 4. ajoute (langue, étiquette) à
    /// `of_notion[nœud]` s'il n'y est pas ; 5. rend l'étiquette.
    pub fn denote_scoped(&mut self, lang_id: LangId, text: &str, calque_node_id: NodeId, node_id: NodeId) -> Result<LabelId, SymbolError> {
        let label_id = self.label_or_create(lang_id, text)?;
        if let Some(&existing) = self.scoped.get(&(lang_id, label_id, calque_node_id)) {
            if existing == node_id {
                return Ok(label_id);
            }
            return Err(SymbolError::ScopeTaken { text: text.to_string(), calque: calque_node_id, existing });
        }
        self.scoped.insert((lang_id, label_id, calque_node_id), node_id);
        self.scoped_by_label.entry((lang_id, label_id)).or_default().push((calque_node_id, node_id));
        self.scoped_by_calque.entry(calque_node_id).or_default().push((lang_id, label_id, node_id));
        let labels = self.of_notion.entry(node_id).or_default();
        if !labels.contains(&(lang_id, label_id)) {
            labels.push((lang_id, label_id));
        }
        Ok(label_id)
    }

    /// undenote_scoped — À quoi ça sert (D108) : retirer un nom de la portée d'un calque (une fonction déplacée hors de sa classe, à
    /// `fold_into`). Exemple : `undenote_scoped(0, "normaliser", classe, 7001)` : la classe ne connaît plus `normaliser` ; rend vrai si
    /// le nom désignait ce nœud. Ce qu'elle fait : si `scoped` lie (langue, étiquette, calque) à ce nœud : retiré de `scoped` et de
    /// `scoped_by_label` (`of_notion` garde l'étiquette : le nœud porte toujours ce nom ailleurs).
    pub fn undenote_scoped(&mut self, lang_id: LangId, text: &str, calque_node_id: NodeId, node_id: NodeId) -> bool {
        let Some(label_id) = self.label_of(lang_id, text) else { return false };
        let key = (lang_id, label_id, calque_node_id);
        if self.scoped.get(&key) != Some(&node_id) || self.scoped_homonyms.contains_key(&key) {
            return false;
        }
        self.scoped.remove(&key);
        if let Some(entries) = self.scoped_by_label.get_mut(&(lang_id, label_id)) {
            entries.retain(|&(calque, node)| (calque, node) != (calque_node_id, node_id));
        }
        if let Some(entries) = self.scoped_by_calque.get_mut(&calque_node_id) {
            entries.retain(|&(lang, label, node)| (lang, label, node) != (lang_id, label_id, node_id));
        }
        true
    }

    /// make_primary — À quoi ça sert (D123) : un nœud renommé porte son nom neuf : son étiquette dans cette langue passe en tête de ses
    /// noms (`name`, `name_in` la rendent ; l'ancienne reste connue). Ce qu'elle fait : l'étiquette du texte (rien si elle n'existe pas),
    /// retirée puis remise en tête de `of_notion[nœud]`.
    pub fn make_primary(&mut self, lang_id: LangId, text: &str, node_id: NodeId) {
        let Some(label_id) = self.label_of(lang_id, text) else { return };
        let labels = self.of_notion.entry(node_id).or_default();
        labels.retain(|&entry| entry != (lang_id, label_id));
        labels.insert(0, (lang_id, label_id));
    }

    /// denote_scoped_homonym — À quoi ça sert (D76) : écrire un SECOND nœud sous un nom déjà pris dans un calque. Symbols ne sait pas
    /// pourquoi deux nœuds peuvent partager un nom : la façade ne l'appelle que pour deux entrées d'un schéma de natures différentes
    /// (le type `paramètre`, le rôle `paramètre`), dans la table du vocabulaire.
    /// Exemple : `denote_scoped(0, "paramètre", python, 120)` puis `denote_scoped_homonym(0, "paramètre", python, 121)` :
    /// `scoped_candidates(0, label, python)` rend `[120, 121]` ; le même appel encore ne change rien.
    /// Ce qu'elle fait : si le nom n'est pas encore pris dans ce calque, `denote_scoped` ; sinon, si le nœud n'est pas déjà parmi les
    /// candidats : la liste des homonymes (créée avec le premier), le nœud ajouté, `scoped_by_label` et `of_notion` comme
    /// `denote_scoped` ; rend l'étiquette.
    pub fn denote_scoped_homonym(&mut self, lang_id: LangId, text: &str, calque_node_id: NodeId, node_id: NodeId) -> Result<LabelId, SymbolError> {
        let label_id = self.label_or_create(lang_id, text)?;
        let key = (lang_id, label_id, calque_node_id);
        let Some(&first_node_id) = self.scoped.get(&key) else {
            return self.denote_scoped(lang_id, text, calque_node_id, node_id);
        };
        let homonyms = self.scoped_homonyms.entry(key).or_insert_with(|| vec![first_node_id]);
        if homonyms.contains(&node_id) {
            return Ok(label_id);
        }
        homonyms.push(node_id);
        self.scoped_by_label.entry((lang_id, label_id)).or_default().push((calque_node_id, node_id));
        self.scoped_by_calque.entry(calque_node_id).or_default().push((lang_id, label_id, node_id));
        let labels = self.of_notion.entry(node_id).or_default();
        if !labels.contains(&(lang_id, label_id)) {
            labels.push((lang_id, label_id));
        }
        Ok(label_id)
    }

    /// rebuild_scoped_by_calque — À quoi ça sert (D142) : refaire l'index par calque après `load` (il n'est pas sauvé).
    /// Exemple : sur `2wiki-contextes` rechargée, l'index est vide avant, complet après. Ce qu'elle fait : vide, puis chaque entrée de
    /// `scoped_by_label` (qui a toutes les dénotations de portée, homonymes compris) rangée sous son calque ; chaque liste triée par
    /// (langue, étiquette, nœud) — l'ordre d'écriture est perdu au rechargement, l'ordre trié est le même à chaque chargement.
    pub(crate) fn rebuild_scoped_by_calque(&mut self) {
        self.scoped_by_calque.clear();
        for (&(lang_id, label_id), entries) in &self.scoped_by_label {
            for &(calque_node_id, node_id) in entries {
                self.scoped_by_calque.entry(calque_node_id).or_default().push((lang_id, label_id, node_id));
            }
        }
        for entries in self.scoped_by_calque.values_mut() {
            entries.sort_unstable();
        }
    }

    /// scoped_in_calque — Exemple (D142) : `scoped_in_calque(log.py)` rend `[(1, «logger», cible), (1, «getLogger», fonction)]`. Ce qu'elle
    /// fait : la liste de l'index, ou la tranche vide.
    pub fn scoped_in_calque(&self, calque_node_id: NodeId) -> &[(LangId, LabelId, NodeId)] {
        self.scoped_by_calque.get(&calque_node_id).map(|entries| entries.as_slice()).unwrap_or(&[])
    }

    /// scoped_get — À quoi ça sert : un étage de la résolution d'un nom : ce que l'étiquette désigne dans CE calque seulement, quand
    /// elle n'y désigne qu'un nœud.
    /// Exemple : `scoped_get(1, b, calcul)` rend `Some(7001)` ; `scoped_get(1, b, module)` rend rien (le module n'a pas de `b`) ; dans
    /// un schéma où « paramètre » est un type et un rôle, rien : c'est `scoped_candidates` qu'il faut lire (D76, pas de choix muet).
    /// Ce qu'elle fait : rien si le nom a des homonymes dans ce calque ; sinon `self.scoped.get(…)`.
    pub fn scoped_get(&self, lang_id: LangId, label_id: LabelId, calque_node_id: NodeId) -> Option<NodeId> {
        let key = (lang_id, label_id, calque_node_id);
        if self.scoped_homonyms.contains_key(&key) {
            return None;
        }
        self.scoped.get(&key).copied()
    }

    /// scoped_candidates — À quoi ça sert (D76) : tous les nœuds qu'un nom désigne dans CE calque : zéro, un, ou plusieurs homonymes.
    /// Exemple : `scoped_candidates(0, paramètre, python)` rend `[type paramètre, rôle paramètre]` ; `scoped_candidates(1, b, calcul)`
    /// rend `[7001]`.
    /// Ce qu'elle fait : la liste des homonymes s'il y en a ; sinon le nœud de `scoped`, ou la liste vide.
    pub fn scoped_candidates(&self, lang_id: LangId, label_id: LabelId, calque_node_id: NodeId) -> Vec<NodeId> {
        let key = (lang_id, label_id, calque_node_id);
        if let Some(homonyms) = self.scoped_homonyms.get(&key) {
            return homonyms.clone();
        }
        self.scoped.get(&key).copied().into_iter().collect()
    }

    /// scoped_of — À quoi ça sert : toutes les dénotations de portée d'une étiquette, tous calques : la forme « par étiquettes » de
    /// `matching` (V3 F2).
    /// Exemple : `scoped_of(1, b)` rend `[(calcul, 7001), (double, 7002)]`, dans l'ordre d'écriture.
    /// Ce qu'elle fait : la liste de `scoped_by_label`, ou la tranche vide.
    pub fn scoped_of(&self, lang_id: LangId, label_id: LabelId) -> &[(NodeId, NodeId)] {
        self.scoped_by_label.get(&(lang_id, label_id)).map(|entries| entries.as_slice()).unwrap_or(&[])
    }

    pub fn denote(&mut self, lang_id: LangId, label_id: LabelId, node_id: NodeId, count: Count) {
        let denotes = &mut self.langs[lang_id as usize].labels[label_id as usize].denotes;
        match denotes
            .iter_mut()
            .find(|(denoted_node_id, _)| *denoted_node_id == node_id)
        {
            Some(entry) => entry.1 += count,
            None => {
                denotes.push((node_id, count));
                self.of_notion
                    .entry(node_id)
                    .or_default()
                    .push((lang_id, label_id))
            }
        }
        denotes.sort_by_key(|denote| std::cmp::Reverse(denote.1));
    }

    pub fn label_of(&self, lang_id: LangId, text: &str) -> Option<LabelId> {
        self.langs
            .get(lang_id as usize)?
            .by_string
            .get(text)
            .copied()
    }

    pub fn label_text(&self, lang_id: LangId, label_id: LabelId) -> &str {
        &self.langs[lang_id as usize].labels[label_id as usize].text
    }

    pub fn denotes_of(&self, lang_id: LangId, label_id: LabelId) -> &[(NodeId, Count)] {
        &self.langs[lang_id as usize].labels[label_id as usize].denotes
    }

    pub fn candidates(&self, lang_id: LangId, text: &str) -> &[(NodeId, Count)] {
        match self.label_of(lang_id, text) {
            Some(label_id) => self.denotes_of(lang_id, label_id),
            None => &[],
        }
    }

    pub fn id_in(&self, lang_id: LangId, text: &str) -> Option<NodeId> {
        self.candidates(lang_id, text)
            .first()
            .map(|(node_id, _)| *node_id)
    }

    /// Le nom d'un nœud dans une langue : sa première étiquette de cette langue. Rien si le nœud n'en a pas.
    pub fn name_in(&self, node_id: NodeId, lang_id: LangId) -> Option<&str> {
        let &(_, label_id) = self
            .of_notion
            .get(&node_id)?
            .iter()
            .find(|(label_lang_id, _)| *label_lang_id == lang_id)?;
        Some(self.label_text(lang_id, label_id))
    }

    /// Le nom d'un nœud dans n'importe quelle langue : sa PREMIÈRE étiquette (D55).
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        let &(lang_id, label_id) = self.of_notion.get(&node_id)?.first()?;
        Some(self.label_text(lang_id, label_id))
    }

    pub fn labels_of(&self, node_id: NodeId) -> &[(LangId, LabelId)] {
        self.of_notion
            .get(&node_id)
            .map(|labels| labels.as_slice())
            .unwrap_or(&[])
    }

    pub fn notions(&self) -> impl Iterator<Item = (NodeId, &str)> + '_ {
        self.of_notion
            .keys()
            .filter_map(|&node_id| self.name(node_id).map(|name| (node_id, name)))
    }

    pub fn notion_count(&self) -> usize {
        self.of_notion.len()
    }

    pub fn len(&self) -> usize {
        self.notion_count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // ════ étape 7, pas 2 : les mots inconnus ════

    /// nearest — À quoi ça sert : un mot inconnu ou mal orthographié → les étiquettes proches de la même langue (Cortex choisit
    /// ensuite).
    /// Exemple : `nearest(1, "chattes", 2)` (1 = « fr ») sur `chat, chats, chien, chatte, chapeau` → `[(id de "chatte", 1), (id de
    /// "chats", 2)]` — `chien` (4) et `chapeau` (4) sont écartés, et seules les longueurs 5 à 9 ont été regardées.
    /// Ce qu'elle fait : prend la langue (liste vide si l'index est inconnu) ; compte les caractères du texte ; pour chaque longueur
    /// candidate entre cette longueur moins la distance maximale (bornée à 0) et cette longueur plus la distance maximale, prend dans
    /// `by_len` les étiquettes de cette longueur, et pour chacune calcule `levenshtein` avec le texte ; garde celles dont la distance
    /// ne dépasse pas le maximum, sous la forme (numéro d'étiquette, distance) ; trie par distance puis par numéro. L'index par
    /// longueur évite de comparer le texte à toute la langue : une chaîne de longueur 12 ne peut pas être à distance 2 d'une chaîne
    /// de longueur 7.
    pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)> {
        let Some(language) = self.langs.get(lang_id as usize) else {
            return Vec::new();
        };
        let text_len = text.chars().count();
        let mut results = Vec::new();
        for candidate_len in text_len.saturating_sub(max_distance)..=text_len + max_distance {
            let Some(label_ids) = language.by_len.get(&candidate_len) else {
                continue;
            };
            for &label_id in label_ids {
                let distance = levenshtein(text, &language.labels[label_id as usize].text);
                if distance <= max_distance {
                    results.push((label_id, distance));
                }
            }
        }
        results.sort_by_key(|&(label_id, distance)| (distance, label_id));
        results
    }

    // ════ étape 7, pas 3 : les formes fléchies ════

    /// add_form — À quoi ça sert : enregistrer « `chats` est la forme de `chat` avec le trait (Number, plural) » — la morphologie, par
    /// langue, dans `Symbols` et pas dans le graphe.
    /// Exemple : `add_form(1, "chats", label de "chat", vec![(1, 1)])` ; `add_form(1, "court", label de "courir", …)` puis
    /// `add_form(1, "court", label de "court", …)` : deux analyses pour une chaîne.
    /// Ce qu'elle fait : dans la table `forms` de la langue, prend la liste des analyses de cette chaîne, créée vide si elle manque,
    /// et y ajoute une `Form` avec ce lemme et ces traits.
    pub fn add_form(&mut self, lang_id: LangId, text: &str, lemma_label_id: LabelId, traits: Vec<(u8, u8)>) {
        self.langs[lang_id as usize]
            .forms
            .entry(Box::from(text))
            .or_default()
            .push(Form { lemma_label_id, traits });
    }

    /// lemma_of — À quoi ça sert : « de quel lemme cette forme vient-elle, avec quels traits ? » (la lecture).
    /// Exemple : (1, « chats ») donne une `Form` dont le lemme est l'étiquette de « chat » et les traits (1, 1) ; (1, « court »)
    /// donne deux `Form`.
    /// Ce qu'elle fait : prend la langue (rien si l'index est inconnu), la liste des analyses de la chaîne dans `forms`, et la rend
    /// en références ; une liste vide si la chaîne n'a pas de forme.
    pub fn lemma_of(&self, lang_id: LangId, text: &str) -> Vec<&Form> {
        self.langs
            .get(lang_id as usize)
            .and_then(|language| language.forms.get(text))
            .map(|forms| forms.iter().collect())
            .unwrap_or_default()
    }

    /// form_of — À quoi ça sert : l'inverse, la génération (SPEC 3.6.5) : « le lemme chat au pluriel ? » donne « chats ».
    /// Exemple : (1, l'étiquette de « chat », [(1, 1)]) donne « chats » ; (1, l'étiquette de « chat », [(1, 2)]) donne rien.
    /// Ce qu'elle fait : parcourt toutes les entrées de `forms` de la langue et rend la première chaîne dont une analyse a exactement
    /// ce lemme et ces traits. Un parcours linéaire de toutes les formes de la langue : accepté, la génération est rare.
    pub fn form_of(&self, lang_id: LangId, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str> {
        self.langs
            .get(lang_id as usize)?
            .forms
            .iter()
            .find(|(_, forms)| forms.iter().any(|form| form.lemma_label_id == lemma_label_id && form.traits == traits))
            .map(|(text, _)| &**text)
    }
}

impl Symbols {
    // ════ étape 8 : la fusion des alias (D49) ════

    /// redirect — À quoi ça sert : après la fusion, les étiquettes doivent pointer sur le survivant : `"voiture"` dénote maintenant
    /// `auto` — les deux noms restent, une seule notion.
    /// Exemple : `labels["voiture"].denotes == [(voiture, 5)]` → `[(auto, 5)]` ; `of_notion[auto]` contient les deux étiquettes.
    /// Ce qu'elle fait : une fonction locale `resolve` suit la chaîne d'alias jusqu'au survivant (garde à 64 pas). Pour chaque
    /// langue et chaque étiquette : sa liste `denotes` est reconstruite, chaque notion remplacée par son survivant, les comptes de
    /// deux notions devenues la même additionnés, puis retriée. Puis `of_notion` est reconstruit : chaque liste passe sous le
    /// survivant de sa notion ; quand deux notions fusionnent, leurs listes d'étiquettes sont réunies sans doublon. Enfin (étape 11)
    /// la portée : chaque calque et chaque nœud désigné passent sous leur survivant.
    pub fn redirect(&mut self, alias: &FxHashMap<NodeId, NodeId>) {
        let resolve = |node_id: NodeId| -> NodeId {
            let mut current_node_id = node_id;
            let mut guard = 0;
            while let Some(&next_node_id) = alias.get(&current_node_id) {
                current_node_id = next_node_id;
                guard += 1;
                if guard > 64 {
                    break;
                }
            }
            current_node_id
        };
        for language in &mut self.langs {
            for label in &mut language.labels {
                let mut merged: Vec<(NodeId, Count)> = Vec::new();
                for &(node_id, count) in &label.denotes {
                    let resolved_node_id = resolve(node_id);
                    match merged.iter_mut().find(|(merged_node_id, _)| *merged_node_id == resolved_node_id) {
                        Some(entry) => entry.1 += count,
                        None => merged.push((resolved_node_id, count)),
                    }
                }
                merged.sort_by_key(|denote| std::cmp::Reverse(denote.1));
                label.denotes = merged;
            }
        }
        let mut of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>> = FxHashMap::default();
        for (&node_id, labels) in &self.of_notion {
            let entry = of_notion.entry(resolve(node_id)).or_default();
            for &label in labels {
                if !entry.contains(&label) {
                    entry.push(label);
                }
            }
        }
        self.of_notion = of_notion;
        // étape 11 : la portée suit les survivants (le calque comme le nœud désigné)
        self.scoped = self
            .scoped
            .iter()
            .map(|(&(lang_id, label_id, calque_node_id), &node_id)| ((lang_id, label_id, resolve(calque_node_id)), resolve(node_id)))
            .collect();
        for entries in self.scoped_by_label.values_mut() {
            for entry in entries.iter_mut() {
                *entry = (resolve(entry.0), resolve(entry.1));
            }
            entries.dedup();
        }
        self.scoped_homonyms = self
            .scoped_homonyms
            .iter()
            .map(|(&(lang_id, label_id, calque_node_id), node_ids)| {
                let mut resolved: Vec<NodeId> = Vec::with_capacity(node_ids.len());
                for &node_id in node_ids {
                    if !resolved.contains(&resolve(node_id)) {
                        resolved.push(resolve(node_id));
                    }
                }
                ((lang_id, label_id, resolve(calque_node_id)), resolved)
            })
            .filter(|(_, node_ids)| node_ids.len() > 1)
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::IdSpace;

    /// Une table vide, puis la langue 0 créée à la main : `Symbols::new()` n'en crée aucune (D55).
    fn fresh() -> (IdSpace, Symbols) {
        let mut symbols = Symbols::new();
        assert_eq!(symbols.lang_id_or_create("fr"), 0);
        (IdSpace::new(), symbols)
    }
    /// Le tampon d'unification, en miniature (ce que fait Takalaya::notion_in) : connu → son id ; sinon un id neuf, relié.
    fn intern(ids: &IdSpace, symbols: &mut Symbols, text: &str) -> Result<NodeId, SymbolError> {
        if text.is_empty() {
            return Err(SymbolError::EmptyName);
        }
        if let Some(node_id) = symbols.id_in(0, text) {
            return Ok(node_id);
        }
        let node_id = ids.next();
        symbols.bind(0, text, node_id)?;
        Ok(node_id)
    }

    #[test]
    fn same_string_returns_same_id() {
        let (ids, mut symbols) = fresh();
        let first_node_id = intern(&ids, &mut symbols, "math").unwrap();
        let second_node_id = intern(&ids, &mut symbols, "math").unwrap();
        assert_eq!(first_node_id, second_node_id);
    }

    #[test]
    fn different_strings_get_different_ids() {
        let (ids, mut symbols) = fresh();
        assert_ne!(intern(&ids, &mut symbols, "math").unwrap(), intern(&ids, &mut symbols, "science").unwrap());
    }

    #[test]
    fn ids_are_contiguous_from_one() {
        let (ids, mut symbols) = fresh();
        assert_eq!(intern(&ids, &mut symbols, "first").unwrap(), 1); // l'id 0 n'existe pas (D52.1)
        assert_eq!(intern(&ids, &mut symbols, "second").unwrap(), 2);
        assert_eq!(intern(&ids, &mut symbols, "first").unwrap(), 1);
        assert_eq!(ids.allocated(), 3);
    }

    #[test]
    fn ten_thousand_distinct_symbols() {
        let (ids, mut symbols) = fresh();
        for index in 0..10_000u32 {
            assert_eq!(intern(&ids, &mut symbols, &format!("symbol_{index}")).unwrap(), index + 1);
        }
        assert_eq!(symbols.notion_count(), 10_000);
    }

    #[test]
    fn read_name_back_from_id() {
        let (ids, mut symbols) = fresh();
        let node_id = intern(&ids, &mut symbols, "guitar").unwrap();
        assert_eq!(symbols.name(node_id), Some("guitar"));
        assert_eq!(symbols.name(999), None);
    }

    #[test]
    fn count_ignores_duplicates() {
        let (ids, mut symbols) = fresh();
        intern(&ids, &mut symbols, "a").unwrap();
        intern(&ids, &mut symbols, "b").unwrap();
        intern(&ids, &mut symbols, "a").unwrap();
        assert_eq!(symbols.len(), 2);
    }

    #[test]
    fn empty_name_rejected() {
        let (ids, mut symbols) = fresh();
        assert_eq!(intern(&ids, &mut symbols, ""), Err(SymbolError::EmptyName));
        assert_eq!(symbols.bind(0, "", 7), Err(SymbolError::EmptyName));
        assert_eq!(symbols.len(), 0);
        assert_eq!(symbols.id_in(0, ""), None);
        assert_eq!(ids.allocated(), 1); // rien n'a été alloué
    }

    #[test]
    fn new_creates_no_language() {
        let mut symbols = Symbols::new();
        assert_eq!(symbols.lang_id("fr"), None);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0); // l'ordre de création fait les numéros
        assert_eq!(symbols.lang_id_or_create("fr"), 1);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0);
    }

    #[test]
    fn name_is_the_first_label_any_language() {
        let (ids, mut symbols) = fresh();
        let en_lang_id = symbols.lang_id_or_create("en");
        let node_id = ids.next();
        symbols.bind(en_lang_id, "cat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // aucune étiquette en langue 0 : la première, en « en »
        symbols.bind(0, "chat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // la première reste la première
        assert_eq!(symbols.name_in(node_id, 0), Some("chat"));
    }

    #[test]
    fn labels_are_not_nodes() {
        let (ids, mut symbols) = fresh();
        let chat_node_id = intern(&ids, &mut symbols, "chat").unwrap();
        assert_eq!(symbols.candidates(0, "chat"), &[(chat_node_id, 1)]);
        let compound_node_id = ids.next(); // un composé : un id sans étiquette — Symbols n'en saura rien
        assert_eq!(symbols.name(compound_node_id), None);
        assert_eq!(symbols.notion_count(), 1);
        let en_lang_id = symbols.lang_id_or_create("en");
        let cat_node_id = ids.next();
        symbols.bind(en_lang_id, "cat", cat_node_id).unwrap(); // deux langues, deux notions…
        assert_ne!(cat_node_id, chat_node_id);
        symbols.denote(0, 0, cat_node_id, 5); // …jusqu'à ce que la nuit fasse dénoter "chat" → cat, plus fort
        assert_eq!(symbols.id_in(0, "chat"), Some(cat_node_id));
        assert_eq!(symbols.name_in(cat_node_id, en_lang_id), Some("cat"));
    }
}

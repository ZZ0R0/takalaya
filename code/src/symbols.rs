use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

use crate::{Count, LabelId, LangId, NodeId};

#[derive(Debug, Error, PartialEq)]
pub enum SymbolError {
    #[error("nom de notion vide")]
    EmptyName,
}

/// Levenshtein — À quoi ça sert : la distance d'édition entre deux chaînes : le nombre minimal de
/// lettres à insérer, supprimer ou remplacer.
/// Exemple : `levenshtein("chattes", "chatte")` vaut 1, `levenshtein("chattes", "chats")` vaut 2.
/// Ce qu'elle fait : la programmation dynamique classique, sur les caractères (pas les octets), avec deux lignes
/// seulement : la ligne courante commence à l'index plus un ; chaque case est le minimum entre la substitution
/// (diagonale + coût 0 ou 1), le dessus plus un, la gauche plus un.
pub fn levenshtein(left: &str, right: &str) -> usize {
    let right_chars: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right_chars.len()).collect();
    let mut current = vec![0; right_chars.len() + 1];
    for (row, left_char) in left.chars().enumerate() {
        current[0] = row + 1;
        for (column, right_char) in right_chars.iter().enumerate() {
            let substitution_cost = usize::from(left_char != *right_char);
            current[column + 1] = (previous[column] + substitution_cost)
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right_chars.len()]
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
    pub(crate) by_string: FxHashMap<Box<str>, LabelId>,
    pub(crate) by_len: FxHashMap<usize, Vec<LabelId>>,
    pub(crate) forms: FxHashMap<Box<str>, Vec<Form>>,
}

/// Agnostique (D55) : `new` ne crée AUCUNE langue — la façade crée ses tables, dans l'ordre qu'elle choisit.
#[derive(Archive, Serialize, Deserialize, Default)]
pub struct Symbols {
    pub(crate) langs: Vec<Language>,
    pub(crate) of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>,
}

impl Symbols {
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
        if text.is_empty() {
            return Err(SymbolError::EmptyName);
        }
        let language = &mut self.langs[lang_id as usize];
        match language.by_string.get(text).copied() {
            Some(label_id) => {
                self.denote(lang_id, label_id, node_id, 1);
                Ok(label_id)
            }
            None => {
                let new_label_id = language.labels.len() as LabelId;
                language.labels.push(Label {
                    text: text.into(),
                    denotes: Vec::new(),
                });
                language.by_string.insert(text.into(), new_label_id);
                language
                    .by_len
                    .entry(text.chars().count())
                    .or_default()
                    .push(new_label_id);
                self.denote(lang_id, new_label_id, node_id, 1);
                Ok(new_label_id)
            }
        }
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

    /// `nearest` — À quoi ça sert : un mot inconnu ou mal orthographié → les étiquettes proches de la même langue
    /// (Cortex choisit ensuite).
    /// Exemple : `nearest(0, "chattes", 2)` sur `chat, chats, chien, chatte, chapeau` → `[(chatte, 1), (chats, 2)]` ;
    /// un index inconnu rend la liste vide.
    /// Ce qu'elle fait : pour chaque longueur entre la longueur du texte moins la distance maximale (bornée à 0) et plus
    /// la distance maximale, prend dans `by_len` les étiquettes de cette longueur, calcule `levenshtein` avec le texte ;
    /// garde celles dont la distance ne dépasse pas le maximum ; trie par distance puis par numéro d'étiquette.
    pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)> {
        let Some(language) = self.langs.get(lang_id as usize) else {
            return Vec::new();
        };
        let text_length = text.chars().count();
        let mut found: Vec<(LabelId, usize)> = Vec::new();
        for candidate_length in text_length.saturating_sub(max_distance)..=text_length + max_distance {
            let Some(label_ids) = language.by_len.get(&candidate_length) else {
                continue;
            };
            for &label_id in label_ids {
                let distance = levenshtein(text, &language.labels[label_id as usize].text);
                if distance <= max_distance {
                    found.push((label_id, distance));
                }
            }
        }
        found.sort_by(|left, right| left.1.cmp(&right.1).then(left.0.cmp(&right.0)));
        found
    }

    /// `add_form` — À quoi ça sert : enregistrer une forme fléchie : `text` est une forme du lemme `lemma_label_id`
    /// avec ses traits. Une même chaîne peut avoir plusieurs analyses (« court »).
    /// Exemple : `add_form(1, "chats", 0, &[(0, 1)])` enregistre « chats » comme forme plurielle du lemme « chat ».
    pub fn add_form(&mut self, lang_id: LangId, text: &str, lemma_label_id: LabelId, traits: &[(u8, u8)]) {
        self.langs[lang_id as usize]
            .forms
            .entry(text.into())
            .or_default()
            .push(Form {
                lemma_label_id,
                traits: traits.to_vec(),
            });
    }

    /// `lemma_of` — À quoi ça sert : les analyses d'une forme, en vrac (le lemme sera traduit en façade).
    /// Exemple : `lemma_of(1, "chats")` rend `[Form { lemma_label_id: 0, traits: [(0, 1)] }]` ; une forme inconnue, `[]`.
    pub fn lemma_of(&self, lang_id: LangId, text: &str) -> Vec<Form> {
        self.langs
            .get(lang_id as usize)
            .and_then(|language| language.forms.get(text))
            .cloned()
            .unwrap_or_default()
    }

    /// `form_of` — À quoi ça sert : la génération inverse : la surface d'un lemme avec ses traits exacts.
    /// Exemple : `form_of(1, 0, &[(0, 1)])` rend `Some("chats")` ; sans analyse exacte, `None`.
    pub fn form_of(&self, lang_id: LangId, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str> {
        let language = self.langs.get(lang_id as usize)?;
        language
            .forms
            .iter()
            .find_map(|(text, forms)| {
                forms
                    .iter()
                    .any(|form| form.lemma_label_id == lemma_label_id && form.traits == traits)
                    .then_some(&**text)
            })
    }

    /// `redirect` — À quoi ça sert : après une fusion d'alias (étape 8, D49), chaque étiquette dénote le
    /// SURVIVANT ; `of_notion` réuni.
    /// Exemple : « voiture » fusionnée dans « auto » : `id_in(1, "voiture")` rend l'id de « auto ».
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
                    match merged
                        .iter_mut()
                        .find(|(merged_node_id, _)| *merged_node_id == resolved_node_id)
                    {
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
    }

    pub fn len(&self) -> usize {
        self.notion_count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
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

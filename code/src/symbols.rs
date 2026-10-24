use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

use crate::{Count, LabelId, LangId, NodeId};

#[derive(Debug, Error, PartialEq)]
pub enum SymbolError {
    #[error("nom de notion vide")]
    EmptyName,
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
    langs: Vec<Language>,
    of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>,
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

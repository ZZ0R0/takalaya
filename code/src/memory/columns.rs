//! Les colonnes de valeurs (étape 4) : des tables à côté du graphe, indexées par id, où l'on range ce qui n'est pas une
//! arête — la valeur 20.0 de la notion « 20 », l'histogramme d'un trait, les jours de lecture, les documents, la phrase
//! d'origine ; puis (étape 5) la table des motifs et la confiance d'un schéma. Le défaut n'est jamais stocké : une notion
//! sans valeur n'a pas d'entrée, un motif à 1,0 n'a pas d'entrée.
use super::*;

impl Memory {
    // ════ pas 2 : les nombres ════

    /// set_numeric — À quoi ça sert : ranger la valeur d'une notion-nombre, à côté du graphe.
    /// Exemple : `set_numeric(71, 20.0)`, où 71 est la notion « 20 » ; puis `numeric(71)` rend `Some(20.0)`.
    /// Ce qu'elle fait : `self.numbers.insert(node_id, value);` — une seconde valeur remplace la première.
    pub fn set_numeric(&mut self, node_id: NodeId, value: f64) {
        self.numbers.insert(node_id, value);
    }

    /// numeric — À quoi ça sert : relire la valeur d'une notion-nombre.
    /// Exemple : `numeric(71)` rend `Some(20.0)` ; sur l'id de « chat », rien.
    /// Ce qu'elle fait : rend `self.numbers.get(&node_id).copied()` (`copied` : un `f64` se copie, on ne rend pas de référence).
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.numbers.get(&node_id).copied()
    }

    // ════ pas 3 : les traits de surface, par langue (D4) ════

    /// add_trait — À quoi ça sert : compter une observation de plus d'un trait, pour une notion, dans une langue.
    /// Exemple : « chat » (56), langue 1, trait 3 : dix fois la catégorie 1 (pluriel), trois fois la catégorie 0 (singulier) ;
    /// `traits(56, 1, 3)` rend alors `{1: 10, 0: 3}`.
    /// Ce qu'elle fait : prend l'histogramme de la clé (notion, langue, trait), créé vide s'il manque (`entry(…).or_default()`) ;
    /// y ajoute 1 à la catégorie, créée à 0 si elle manque (`entry(category).or_insert(0)`, puis `+= 1`).
    pub fn add_trait(&mut self, node_id: NodeId, lang_id: u16, trait_id: u8, category: u8) {
        let histogram = self.traits.entry((node_id, lang_id, trait_id)).or_default();
        *histogram.entry(category).or_insert(0) += 1;
    }

    /// traits — À quoi ça sert : relire l'histogramme d'un trait.
    /// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})` ; `traits(56, 1, 4)` rend rien (jamais observé).
    /// Ce qu'elle fait : rend `self.traits.get(&(node_id, lang_id, trait_id))`.
    pub fn traits(&self, node_id: NodeId, lang_id: u16, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
        self.traits.get(&(node_id, lang_id, trait_id))
    }

    // ════ pas 4 : le timecode et la provenance, par composé (D28, D29) ════

    /// mark_seen — À quoi ça sert : noter qu'un composé a été lu ce jour-là. Le jour vient de l'appelant, jamais d'une horloge.
    /// Exemple : `mark_seen(old, 1000)` puis `seen(old)` rend `Some((1000, 1000))` ; après `mark_seen(old, 1200)` puis
    /// `mark_seen(old, 900)`, `Some((900, 1200))`.
    /// Ce qu'elle fait : prend l'entrée du composé, créée à `(day, day)` si elle manque (`or_insert`) ; abaisse le premier jour
    /// au minimum des deux (`min`), élève le dernier au maximum (`max`).
    pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
        let (first_day, last_day) = self.seen.entry(compound_node_id).or_insert((day, day));
        *first_day = (*first_day).min(day);
        *last_day = (*last_day).max(day);
    }

    /// seen — À quoi ça sert : relire (premier jour, dernier jour).
    /// Exemple : `seen(old)` rend `Some((1000, 1000))` ; un composé jamais marqué rend rien.
    /// Ce qu'elle fait : rend `self.seen.get(&compound_node_id).copied()`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.seen.get(&compound_node_id).copied()
    }

    /// add_provenance — À quoi ça sert : « dans quel document a-t-on lu ça ? », huit documents au plus par composé.
    /// Exemple : vingt documents différents ajoutés à `old` : `provenance(old)` en garde les huit premiers ; ajouter deux fois le
    /// même document ne l'inscrit qu'une fois.
    /// Ce qu'elle fait : prend la liste du composé, créée vide si elle manque ; si elle a moins de huit entrées et ne contient pas
    /// déjà ce document (`contains`), l'ajoute (`push`).
    pub fn add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: u32) {
        const MAX_DOCUMENTS: usize = 8;
        let documents = self.provenance.entry(compound_node_id).or_default();
        if documents.len() < MAX_DOCUMENTS && !documents.contains(&doc_node_id) {
            documents.push(doc_node_id);
        }
    }

    /// provenance — À quoi ça sert : relire les documents d'un composé.
    /// Exemple : `provenance(old)` rend les huit ids ; un composé sans document rend la tranche vide `&[]`.
    /// Ce qu'elle fait : rend la liste en tranche (`as_slice`), ou `&[]` si le composé n'a pas d'entrée.
    pub fn provenance(&self, compound_node_id: NodeId) -> &[u32] {
        self.provenance
            .get(&compound_node_id)
            .map(|documents| documents.as_slice())
            .unwrap_or(&[])
    }

    /// weight_recent — À quoi ça sert : un poids qui décroît avec le temps. Le compte reste entier ; ceci est un score calculé à la
    /// lecture.
    /// Exemple : au jour 9100, avec une demi-vie de 365 jours : `old` vaut 50 000 × 2^(−8100 / 365) ≈ 0,01 ; `neg` vaut
    /// 200 × 2^(−100 / 365) ≈ 165. La négation récente gagne (T4.11).
    /// Ce qu'elle fait : 1. le compte du composé, `self.compound_count(id)?`, converti en `f32` ; 2. son dernier jour, par
    /// `self.seen(id)?` ; 3. rend `compte × 2^(−(now_day − dernier jour) / half_life_days)`, l'écart borné à 0 par
    /// `saturating_sub` (un « maintenant » antérieur au dernier jour ne donne pas un poids plus grand que le compte).
    pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
        let count = self.compound_count(compound_node_id)? as f32;
        let (_first_day, last_day) = self.seen(compound_node_id)?;
        let elapsed_days = now_day.saturating_sub(last_day) as f32;
        Some(count * 2f32.powf(-elapsed_days / half_life_days as f32))
    }

    // ════ pas 5 : la surface, par langue (D25) ════

    /// set_surface — À quoi ça sert : garder le texte d'origine d'un composé, par langue.
    /// Exemple : `set_surface(e, 1, "Rust is fast")` puis `set_surface(e, 1, "Rust is quick")` : `surface(e, 1)` rend « Rust is fast ».
    /// Ce qu'elle fait : insère `Box::from(text)` sous la clé (composé, langue) seulement si elle est absente
    /// (`entry(…).or_insert_with(…)`) : la première surface gagne.
    pub fn set_surface(&mut self, compound_node_id: NodeId, lang_id: u16, text: &str) {
        self.surface
            .entry((compound_node_id, lang_id))
            .or_insert_with(|| Box::from(text));
    }

    /// surface — À quoi ça sert : relire le texte d'origine.
    /// Exemple : `surface(e, 1)` rend « Rust is fast » ; `surface(e, 2)` rend rien.
    /// Ce qu'elle fait : rend le texte de la clé (composé, langue), en `&str` (`map(|text| &**text)`), ou rien.
    pub fn surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str> {
        self.surface
            .get(&(compound_node_id, lang_id))
            .map(|text| &**text)
    }

    // ════ étape 5, pas 3 : la table des motifs (D24, D50) ════

    /// set_motif — À quoi ça sert : poser la confiance d'un motif (une suite de rôles : `[≈, agent]`), pour une tête ou pour toutes.
    /// Exemple : `set_motif(vec![8, 58], None, 0.8)` ([≈, agent], toute tête) ; `set_motif(vec![8, 58], None, 1.0)` retire l'entrée.
    /// Ce qu'elle fait : si la confiance vaut 1,0 à 1e-9 près, retire la clé (rôles, tête) de la table ; sinon l'insère ou la remplace.
    pub fn set_motif(&mut self, role_node_ids: Vec<NodeId>, head_node_id: Option<NodeId>, confidence: f32) {
        let key = (role_node_ids, head_node_id);
        if (confidence - 1.0).abs() < 1e-9 {
            self.motifs.remove(&key);
        } else {
            self.motifs.insert(key, confidence);
        }
    }

    /// motif_confidence — À quoi ça sert : la confiance à appliquer à un pas du raisonneur.
    /// Exemple : après l'exemple, `motif_confidence(&[8, 58], Some(hunt))` vaut 0,8 (pas d'entrée pour hunt, celle sans tête
    /// s'applique) ; `motif_confidence(&[2], None)` vaut 1,0.
    /// Ce qu'elle fait : 1. cherche la clé (rôles, tête) ; 2. si elle manque et qu'une tête était donnée, cherche (rôles, aucune tête) ;
    /// 3. si rien, rend 1,0.
    pub fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        let with_head = (role_node_ids.to_vec(), head_node_id);
        if let Some(&confidence) = self.motifs.get(&with_head) {
            return confidence;
        }
        if head_node_id.is_some() {
            let without_head = (role_node_ids.to_vec(), None);
            if let Some(&confidence) = self.motifs.get(&without_head) {
                return confidence;
            }
        }
        1.0
    }

    /// motifs — À quoi ça sert : toute la table, pour l'afficher ou la sauver.
    /// Exemple : après l'exemple, `[([8, 58], None, 0.8)]`.
    /// Ce qu'elle fait : rend chaque entrée en (rôles copiés, tête, confiance), dans l'ordre de la table de hachage.
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        self.motifs
            .iter()
            .map(|((role_node_ids, head_node_id), &confidence)| (role_node_ids.clone(), *head_node_id, confidence))
            .collect()
    }

    // ════ étape 5, pas 5 : la confiance d'un schéma (remplie par la nuit, étape 8) ════

    /// set_confidence — À quoi ça sert : poser la confiance d'un nœud dérivé (la couverture d'un schéma, étape 8).
    /// Exemple : `set_confidence(schéma, 0.92)` ; puis `confidence(schéma)` rend `Some(0.92)`.
    /// Ce qu'elle fait : `self.confidence.insert(node_id, confidence);`.
    pub fn set_confidence(&mut self, node_id: NodeId, confidence: f32) {
        self.confidence.insert(node_id, confidence);
    }

    /// confidence — À quoi ça sert : relire cette confiance.
    /// Exemple : `confidence(schéma)` rend `Some(0.92)` ; sur une notion lue, rien.
    /// Ce qu'elle fait : rend `self.confidence.get(&node_id).copied()`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.confidence.get(&node_id).copied()
    }

    // ════ étape 11 (D70) : les étendues et les textes sources ════

    /// set_span — À quoi ça sert : l'endroit d'un texte source d'où vient un nœud : pour citer (« ligne 14 ») et pour réécrire le
    /// fichier sans toucher à ce qui n'a pas changé.
    /// Exemple : `set_span(littéral, dates, 13, 35)` : le littéral occupe les octets 13 à 35 (fin exclue) du texte de `dates.py`.
    /// Ce qu'elle fait : `self.spans.insert(node_id, (file_node_id, start, end))` — une seconde étendue remplace la première.
    pub fn set_span(&mut self, node_id: NodeId, file_node_id: NodeId, start: u32, end: u32) {
        self.spans.insert(node_id, (file_node_id, start, end));
    }

    /// span — Exemple : `span(littéral)` rend `Some((dates, 13, 35))` ; un nœud sans étendue, rien.
    /// Ce qu'elle fait : rend `self.spans.get(&node_id).copied()`.
    pub fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.spans.get(&node_id).copied()
    }

    /// remove_span — Exemple : après `remove_span(littéral)`, `span(littéral)` rend rien. Ce qu'elle fait : retire l'entrée.
    pub fn remove_span(&mut self, node_id: NodeId) {
        self.spans.remove(&node_id);
    }

    /// spans_in — À quoi ça sert : toutes les étendues d'un fichier, pour les décaler après une réécriture (`fold_into`).
    /// Exemple : `spans_in(dates)` rend `[(littéral, 13, 35), (ligne1, 0, 36), …]`, triées par (début, fin décroissante, nœud).
    /// Ce qu'elle fait : parcourt la colonne, garde les étendues de ce fichier, les trie.
    pub fn spans_in(&self, file_node_id: NodeId) -> Vec<(NodeId, u32, u32)> {
        let mut spans: Vec<(NodeId, u32, u32)> = self
            .spans
            .iter()
            .filter(|&(_, &(span_file_node_id, _, _))| span_file_node_id == file_node_id)
            .map(|(&node_id, &(_, start, end))| (node_id, start, end))
            .collect();
        spans.sort_by(|left, right| left.1.cmp(&right.1).then(right.2.cmp(&left.2)).then(left.0.cmp(&right.0)));
        spans
    }

    /// set_source — À quoi ça sert : le texte source d'un calque fichier, octet pour octet (commentaires et blancs compris).
    /// Exemple : `set_source(dates, "FORME_DATE = r\"d:\\d{4}\"\n")`. Ce qu'elle fait : insère `Box::from(text)` (remplace l'ancien).
    pub fn set_source(&mut self, file_node_id: NodeId, text: &str) {
        self.sources.insert(file_node_id, Box::from(text));
    }

    /// source — Exemple : `source(dates)` rend le texte posé ; un calque sans texte, rien. Ce qu'elle fait : la table, en `&str`.
    pub fn source(&self, file_node_id: NodeId) -> Option<&str> {
        self.sources.get(&file_node_id).map(|text| &**text)
    }
}

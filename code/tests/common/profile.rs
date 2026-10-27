//! Aides de test, pas 3.4.5 (étape 2) : le rôle de Cortex pour la famille comptée (D56).
//! Cortex résout ses chaînes en ids (`intern`, `role`, `vocabulary_id`), puis appelle l'API par ids.
//! takalaya n'a pas d'API par chaînes : ces aides sont la commodité des tests, pas une couche du moteur.
//! N'utilise que des fonctions qui existent à la fin du pas 3.4.5.
#![allow(dead_code)]
use takalaya::schema::is_prose_name;
use takalaya::{Count, Families, NodeId, Takalaya, TakalayaError, PMI};

/// Les familles des bases de test (D58) : les numéros que CE remplisseur choisit, comme Cortex choisira les siens.
/// Une base peut en choisir d'autres : T10.11 vérifie qu'elle répond exactement pareil.
pub const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };

pub trait Profil {
    /// Un mot du texte → son id, créé s'il manque.
    fn w(&mut self, word: &str) -> NodeId;
    /// Un nom de rôle → son id, créé s'il manque.
    fn r(&mut self, role: &str) -> NodeId;
    /// Un nom du vocabulaire → son id (doit exister).
    fn v(&self, name: &str) -> NodeId;
    /// La valeur d'un rôle, en écriture : un mot du vocabulaire pour un rôle fermé (portée, comparateur), sinon un mot du texte.
    fn value(&mut self, role: NodeId, text: &str) -> Result<NodeId, TakalayaError>;
    /// La même règle, en lecture, sans rien créer.
    fn value_id(&self, role: NodeId, text: &str) -> Option<NodeId>;
    fn accumulate_s(&mut self, source: &str, role: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    /// `accumulate_s(source, "assoc", target, count)` : la co-occurrence de l'étape 1, rôle écrit en toutes lettres.
    fn assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    fn replace_assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    fn weight_s(&self, source: &str, role: &str, target: &str) -> Option<Count>;
    fn weight_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<Count>;
    fn weight_all_s(&self, source: &str, target: &str) -> Option<Count>;
    fn pmi_s(&self, source: &str, role: &str, target: &str) -> Option<PMI>;
    fn pmi_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<PMI>;
    fn pmi_assoc_s(&self, source: &str, target: &str) -> Option<PMI>;
    /// Les cibles d'un rôle, par nom, triées comme D19 : compte décroissant, puis nom croissant.
    fn links_s(&self, source: &str, role: &str) -> Vec<(&str, Count)>;
    fn links_all_s(&self, source: &str) -> Vec<(&str, Count)>;
    fn closests_s(&self, source: &str) -> Vec<(&str, f32)>;
}

/// role_s — Un nom de rôle → son id, créé s'il manque ; un nom de la prose (`polarité`, `is_a`…) crée d'abord `schéma:prose` (D84 : la
/// prose n'existe pas dans une base qui n'en a jamais écrit, et ses noms y sont des données, plus des réservés).
pub fn role_s(t: &mut Takalaya, role: &str) -> Result<NodeId, TakalayaError> {
    if let Some(id) = t.vocabulary_id(role)
        && t.memory().has(id, t.families().nature, takalaya::EST, takalaya::ROLE)
    {
        return Ok(id); // le cas courant, sans comparer de chaînes : le rôle existe déjà
    }
    if is_prose_name(role) {
        t.prose()?;
    }
    t.role(role)
}

/// Le tri de présentation (D19) : compte décroissant, puis nom croissant.
pub fn by_count_then_name(t: &Takalaya, pairs: Vec<(NodeId, Count)>) -> Vec<(&str, Count)> {
    let mut named: Vec<(&str, Count)> = pairs.into_iter().filter_map(|(id, count)| t.name(id).map(|name| (name, count))).collect();
    named.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    named
}

impl Profil for Takalaya {
    fn w(&mut self, word: &str) -> NodeId {
        self.intern(word).unwrap()
    }
    fn r(&mut self, role: &str) -> NodeId {
        role_s(self, role).unwrap()
    }
    fn v(&self, name: &str) -> NodeId {
        self.vocabulary_id(name).unwrap()
    }
    fn value(&mut self, role: NodeId, text: &str) -> Result<NodeId, TakalayaError> {
        if self.takes_closed_values(role) && let Some(id) = self.vocabulary_id(text) {
            return Ok(id);
        }
        self.intern(text) // une valeur fermée inconnue devient un mot : takalaya la refusera (ValueNotAllowed, D82)
    }
    fn value_id(&self, role: NodeId, text: &str) -> Option<NodeId> {
        if self.takes_closed_values(role) { self.vocabulary_id(text) } else { self.id(text) }
    }
    fn accumulate_s(&mut self, source: &str, role: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = role_s(self, role)?;
        let target = self.value(role, target)?;
        self.accumulate(source, role, target, count)
    }
    fn assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        self.accumulate_s(source, "assoc", target, count)
    }
    fn replace_assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let target = self.intern(target)?;
        let assoc = self.role("assoc")?;
        self.replace(source, assoc, target, count)
    }
    fn weight_s(&self, source: &str, role: &str, target: &str) -> Option<Count> {
        self.weight_id_s(self.id(source)?, role, target)
    }
    fn weight_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<Count> {
        let role = self.vocabulary_id(role)?;
        self.weight(source, role, self.value_id(role, target)?)
    }
    fn weight_all_s(&self, source: &str, target: &str) -> Option<Count> {
        self.weight_all(self.id(source)?, self.id(target)?)
    }
    fn pmi_s(&self, source: &str, role: &str, target: &str) -> Option<PMI> {
        self.pmi_id_s(self.id(source)?, role, target)
    }
    fn pmi_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<PMI> {
        let role = self.vocabulary_id(role)?;
        self.pmi(source, role, self.value_id(role, target)?)
    }
    fn pmi_assoc_s(&self, source: &str, target: &str) -> Option<PMI> {
        self.pmi_s(source, "assoc", target)
    }
    fn links_s(&self, source: &str, role: &str) -> Vec<(&str, Count)> {
        let (Some(source), Some(role)) = (self.id(source), self.vocabulary_id(role)) else { return Vec::new() };
        by_count_then_name(self, self.links(source, role))
    }
    fn links_all_s(&self, source: &str) -> Vec<(&str, Count)> {
        let Some(source) = self.id(source) else { return Vec::new() };
        by_count_then_name(self, self.links_all(source))
    }
    fn closests_s(&self, source: &str) -> Vec<(&str, f32)> {
        let Some(source) = self.id(source) else { return Vec::new() };
        let mut named: Vec<(&str, f32)> = self.closests(source).into_iter().filter_map(|(id, score)| self.name(id).map(|name| (name, score))).collect();
        named.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        named
    }
}

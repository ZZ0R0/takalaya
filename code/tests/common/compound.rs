//! Aides de test, pas 7 et 8 (étape 2) : le composé, par les noms. Demande `profile.rs` (pour `value`).
#![allow(dead_code)]
use crate::profile::Profil;
use takalaya::{Count, NodeId, Takalaya, TakalayaError};

pub trait Composes {
    /// (rôle, partie) par les noms → par ids, en créant ce qui manque (la valeur d'un rôle fermé vient du vocabulaire).
    fn parts_s(&mut self, parts: &[(&str, &str)]) -> Result<Vec<(NodeId, NodeId)>, TakalayaError>;
    /// La même traduction sans rien créer : rien si un nom manque.
    fn parts_r(&self, parts: &[(&str, &str)]) -> Option<Vec<(NodeId, NodeId)>>;
    fn compound_s(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError>;
    fn event_s(&mut self, verb: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;
    /// Un événement dont les parties sont déjà des ids (un composé comme participant, étape 3).
    fn event_ids_s(&mut self, verb: &str, parts: &[(&str, NodeId)]) -> Result<NodeId, TakalayaError>;
    fn group_s(&mut self, noun: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;
    fn find_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<NodeId>;
    /// `matching` par les noms ; un nom inconnu dans la tête, les parties ou les natures rend une liste vide.
    fn matching_s(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId>;
    fn occurrences_s(&self, text: &str, role: &str) -> Vec<NodeId>;
    /// Les parties d'un composé : (nom du rôle, rendu de la partie).
    fn participants_s(&self, compound: NodeId) -> Vec<(&str, String)>;
}

impl Composes for Takalaya {
    fn parts_s(&mut self, parts: &[(&str, &str)]) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        let mut ids = Vec::with_capacity(parts.len());
        for (role, part) in parts {
            let role = crate::profile::role_s(self, role)?;
            ids.push((role, self.value(role, part)?));
        }
        Ok(ids)
    }
    fn parts_r(&self, parts: &[(&str, &str)]) -> Option<Vec<(NodeId, NodeId)>> {
        parts.iter().map(|(role, part)| {
            let role = self.vocabulary_id(role)?;
            Some((role, self.value_id(role, part)?))
        }).collect()
    }
    fn compound_s(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
        let head = self.intern(head)?;
        let parts = self.parts_s(parts)?;
        self.compound(head, &parts, count)
    }
    fn event_s(&mut self, verb: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError> {
        let verb = self.intern(verb)?;
        let parts = self.parts_s(parts)?;
        self.event(verb, &parts)
    }
    fn event_ids_s(&mut self, verb: &str, parts: &[(&str, NodeId)]) -> Result<NodeId, TakalayaError> {
        let verb = self.intern(verb)?;
        let mut ids = Vec::with_capacity(parts.len());
        for (role, part) in parts {
            ids.push((crate::profile::role_s(self, role)?, *part));
        }
        self.event(verb, &ids)
    }
    fn group_s(&mut self, noun: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError> {
        let noun = self.intern(noun)?;
        let parts = self.parts_s(parts)?;
        self.group(noun, &parts)
    }
    fn find_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<NodeId> {
        self.find(self.id(head)?, &self.parts_r(parts)?)
    }
    fn matching_s(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId> {
        let head = match head {
            Some(head) => match self.id(head) {
                Some(id) => Some(id),
                None => return Vec::new(),
            },
            None => None,
        };
        let Some(parts) = self.parts_r(parts) else { return Vec::new() };
        let forbidden: Vec<(NodeId, NodeId)> = forbidden.iter().filter_map(|pair| self.parts_r(&[*pair]).map(|ids| ids[0])).collect();
        let Some(natures) = natures.iter().map(|nature| self.vocabulary_id(nature)).collect::<Option<Vec<_>>>() else { return Vec::new() };
        self.matching(head, &parts, &forbidden, &natures)
    }
    fn occurrences_s(&self, text: &str, role: &str) -> Vec<NodeId> {
        let Some(role) = self.vocabulary_id(role) else { return Vec::new() };
        match self.value_id(role, text) {
            Some(id) => self.occurrences(id, role),
            None => Vec::new(),
        }
    }
    fn participants_s(&self, compound: NodeId) -> Vec<(&str, String)> {
        self.parts(compound).into_iter().map(|(role, part)| (self.name(role).unwrap_or("?"), self.render(part))).collect()
    }
}

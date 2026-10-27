//! Aides de test, étape 4 : la portée, les quantités, la provenance, par les noms. Demande `profile.rs`.
#![allow(dead_code)]
use crate::profile::Profil;
use takalaya::{Count, NodeId, Takalaya, TakalayaError};

pub trait Portee {
    /// `unit{valeur: value, cmp: cmp}` : l'unité est un mot, la valeur un nombre écrit, le comparateur un mot du vocabulaire.
    fn quantity_s(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, TakalayaError>;
    /// Un lien de profil vers une quantité déjà créée : `source →rôle→ quantité`.
    fn accumulate_q_s(&mut self, source: &str, role: &str, quantity: NodeId, count: Count) -> Result<(), TakalayaError>;
    fn tense_s(&self, compound: NodeId) -> Option<&str>;
    fn modality_s(&self, compound: NodeId) -> Option<&str>;
    fn quantifier_s(&self, group: NodeId) -> Option<&str>;
    fn numeric_s(&self, text: &str) -> Option<f64>;
    fn quantities_s(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>, Count)>;
    fn mean_quantity_s(&self, source: &str, role: &str) -> Option<(f64, &str)>;
    fn add_provenance_s(&mut self, compound: NodeId, doc: &str) -> Result<(), TakalayaError>;
    fn provenance_s(&self, compound: NodeId) -> Vec<&str>;
}

impl Portee for Takalaya {
    fn quantity_s(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, TakalayaError> {
        let unit = self.intern(unit)?;
        let number = self.number(value)?;
        let cmp = match cmp {
            Some(cmp) => {
                let cmp_role = self.prose()?.cmp;
                Some(self.value(cmp_role, cmp)?)
            }
            None => None,
        };
        self.quantity(unit, number, cmp)
    }
    fn accumulate_q_s(&mut self, source: &str, role: &str, quantity: NodeId, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = crate::profile::role_s(self, role)?;
        self.accumulate(source, role, quantity, count)
    }
    fn tense_s(&self, compound: NodeId) -> Option<&str> {
        self.name(self.tense(compound)?)
    }
    fn modality_s(&self, compound: NodeId) -> Option<&str> {
        self.name(self.modality(compound)?)
    }
    fn quantifier_s(&self, group: NodeId) -> Option<&str> {
        self.name(self.quantifier(group)?)
    }
    fn numeric_s(&self, text: &str) -> Option<f64> {
        self.numeric(self.id(text)?)
    }
    fn quantities_s(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>, Count)> {
        let (Some(source), Some(role)) = (self.id(source), self.vocabulary_id(role)) else { return Vec::new() };
        self.quantities(source, role).into_iter()
            .filter_map(|(value, unit, cmp, count)| Some((value, self.name(unit)?, cmp.and_then(|cmp| self.name(cmp)), count)))
            .collect()
    }
    fn mean_quantity_s(&self, source: &str, role: &str) -> Option<(f64, &str)> {
        let (mean, unit) = self.mean_quantity(self.id(source)?, self.vocabulary_id(role)?)?;
        Some((mean, self.name(unit)?))
    }
    fn add_provenance_s(&mut self, compound: NodeId, doc: &str) -> Result<(), TakalayaError> {
        let doc = self.intern(doc)?;
        self.add_provenance(compound, doc);
        Ok(())
    }
    fn provenance_s(&self, compound: NodeId) -> Vec<&str> {
        self.provenance(compound).iter().filter_map(|&doc| self.name(doc)).collect()
    }
}

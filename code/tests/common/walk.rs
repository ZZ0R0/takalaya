//! Aides de test, étape 5 : la question, les motifs, les arêtes dérivées, par les noms. Demande `profile.rs`.
#![allow(dead_code)]
use crate::profile::Profil;
use takalaya::memory::Skeleton;
use takalaya::{NodeId, Takalaya, TakalayaError};

pub trait Parcours {
    /// Le squelette d'une question, sans rien créer : rien si un nom est inconnu.
    fn question_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<Skeleton>;
    fn set_motif_s(&mut self, roles: &[&str], confidence: f32) -> Result<(), TakalayaError>;
    fn set_motif_for_s(&mut self, roles: &[&str], head: &str, confidence: f32) -> Result<(), TakalayaError>;
    /// La table des motifs, par les noms, triée par la liste des rôles.
    fn motifs_s(&self) -> Vec<(Vec<&str>, Option<&str>, f32)>;
    fn derived_ids_s(&self, source: NodeId, role: &str) -> Vec<(NodeId, f32)>;
    fn link_derived_s(&mut self, source: &str, role: &str, target: &str, confidence: f32) -> Result<(), TakalayaError>;
}

impl Parcours for Takalaya {
    fn question_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<Skeleton> {
        let head = self.id(head)?;
        let parts: Option<Vec<(NodeId, NodeId)>> = parts.iter().map(|(role, part)| {
            let role = self.vocabulary_id(role)?;
            Some((role, self.value_id(role, part)?))
        }).collect();
        Some(Skeleton::canonical(&self.memory().layout(), head, &parts?))
    }
    fn set_motif_s(&mut self, roles: &[&str], confidence: f32) -> Result<(), TakalayaError> {
        let roles: Vec<NodeId> = roles.iter().map(|role| crate::profile::role_s(self, role)).collect::<Result<_, _>>()?;
        self.set_motif(&roles, None, confidence);
        Ok(())
    }
    fn set_motif_for_s(&mut self, roles: &[&str], head: &str, confidence: f32) -> Result<(), TakalayaError> {
        let roles: Vec<NodeId> = roles.iter().map(|role| crate::profile::role_s(self, role)).collect::<Result<_, _>>()?;
        let head = self.intern(head)?;
        self.set_motif(&roles, Some(head), confidence);
        Ok(())
    }
    fn motifs_s(&self) -> Vec<(Vec<&str>, Option<&str>, f32)> {
        let mut named: Vec<(Vec<&str>, Option<&str>, f32)> = self.motifs().into_iter()
            .map(|(roles, head, confidence)| {
                let role_names: Vec<&str> = roles.iter().map(|&role| self.name(role).unwrap_or("?")).collect();
                (role_names, head.and_then(|head| self.name(head)), confidence)
            })
            .collect();
        named.sort_by(|a, b| a.0.cmp(&b.0));
        named
    }
    fn derived_ids_s(&self, source: NodeId, role: &str) -> Vec<(NodeId, f32)> {
        self.vocabulary_id(role).map(|role| self.derived(source, role)).unwrap_or_default()
    }
    fn link_derived_s(&mut self, source: &str, role: &str, target: &str, confidence: f32) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = crate::profile::role_s(self, role)?;
        let target = self.intern(target)?;
        self.link_derived(source, role, target, confidence)
    }
}

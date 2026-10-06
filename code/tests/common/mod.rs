//! Le rôle de Cortex dans les tests (D56) : RÉSOUDRE les chaînes en ids, puis appeler l'API par ids.
//! takalaya n'a pas d'API par chaînes ; ces aides sont la commodité des tests, pas une couche du moteur.
//! Règle de résolution, celle que Cortex suit : un mot → `intern` (écrire) / `id` (lire) ; un nom de rôle →
//! `role` / `vocabulary_id` ; la valeur d'un rôle fermé (portée, comparateur) → `vocabulary_id`.
#![allow(dead_code)]
use takalaya::export::Subgraph;
use takalaya::memory::Skeleton;
use takalaya::{takes_vocabulary_value, Count, NodeId, Takalaya, TakalayaError, LAYOUT, PMI};

pub trait Texte {
    // ── résoudre ──
    fn w(&mut self, word: &str) -> NodeId;
    fn r(&mut self, role: &str) -> NodeId;
    fn v(&self, name: &str) -> NodeId;
    fn value(&mut self, role: NodeId, text: &str) -> Result<NodeId, TakalayaError>;
    fn value_id(&self, role: NodeId, text: &str) -> Option<NodeId>;
    fn parts_s(&mut self, parts: &[(&str, &str)]) -> Result<Vec<(NodeId, NodeId)>, TakalayaError>;
    fn parts_r(&self, parts: &[(&str, &str)]) -> Option<Vec<(NodeId, NodeId)>>;
    // ── écrire ──
    fn accumulate_s(&mut self, source: &str, role: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    fn assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    fn replace_assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError>;
    fn compound_s(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError>;
    fn event_s(&mut self, verb: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;
    fn event_ids_s(&mut self, verb: &str, parts: &[(&str, NodeId)]) -> Result<NodeId, TakalayaError>;
    fn group_s(&mut self, noun: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;
    fn quantity_s(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, TakalayaError>;
    fn accumulate_q_s(&mut self, source: &str, role: &str, quantity: NodeId, count: Count) -> Result<(), TakalayaError>;
    fn link_derived_s(&mut self, source: &str, role: &str, target: &str, confidence: f32) -> Result<(), TakalayaError>;
    fn set_motif_s(&mut self, roles: &[&str], confidence: f32) -> Result<(), TakalayaError>;
    fn set_motif_for_s(&mut self, roles: &[&str], head: &str, confidence: f32) -> Result<(), TakalayaError>;
    fn add_provenance_s(&mut self, compound: NodeId, doc: &str) -> Result<(), TakalayaError>;
    // ── lire ──
    fn weight_s(&self, source: &str, role: &str, target: &str) -> Option<Count>;
    fn weight_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<Count>;
    fn weight_all_s(&self, source: &str, target: &str) -> Option<Count>;
    fn pmi_s(&self, source: &str, role: &str, target: &str) -> Option<PMI>;
    fn pmi_id_s(&self, source: NodeId, role: &str, target: &str) -> Option<PMI>;
    fn pmi_assoc_s(&self, source: &str, target: &str) -> Option<PMI>;
    fn links_s(&self, source: &str, role: &str) -> Vec<(&str, Count)>;
    fn links_all_s(&self, source: &str) -> Vec<(&str, Count)>;
    fn closests_s(&self, source: &str) -> Vec<(&str, f32)>;
    fn find_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<NodeId>;
    fn matching_s(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId>;
    fn question_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<Skeleton>;
    fn is_s(&self, word: &str, nature: &str) -> bool;
    fn is_id_s(&self, node: NodeId, nature: &str) -> bool;
    fn members_s(&self, nature: &str) -> Vec<&str>;
    fn occurrences_s(&self, text: &str, role: &str) -> Vec<NodeId>;
    fn participants_s(&self, compound: NodeId) -> Vec<(&str, String)>;
    fn detours_s(&self, compound: NodeId) -> Vec<(&str, String)>;
    fn top_level_s(&self, verb: &str) -> Vec<NodeId>;
    fn tense_s(&self, compound: NodeId) -> Option<&str>;
    fn modality_s(&self, compound: NodeId) -> Option<&str>;
    fn quantifier_s(&self, group: NodeId) -> Option<&str>;
    fn numeric_s(&self, text: &str) -> Option<f64>;
    fn quantities_s(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>, Count)>;
    fn mean_quantity_s(&self, source: &str, role: &str) -> Option<(f64, &str)>;
    fn motifs_s(&self) -> Vec<(Vec<&str>, Option<&str>, f32)>;
    fn derived_ids_s(&self, source: NodeId, role: &str) -> Vec<(NodeId, f32)>;
    fn provenance_s(&self, compound: NodeId) -> Vec<&str>;
    fn sounds_like_s(&self, word: &str) -> Vec<&str>;
    fn neighborhood_s(&self, word: &str, hops: usize, max_nodes: usize) -> Subgraph;
}

/// Le tri de présentation (D19) : compte décroissant, puis nom croissant.
fn by_count_then_name(t: &Takalaya, pairs: Vec<(NodeId, Count)>) -> Vec<(&str, Count)> {
    let mut named: Vec<(&str, Count)> = pairs.into_iter().filter_map(|(id, count)| t.name(id).map(|name| (name, count))).collect();
    named.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    named
}

impl Texte for Takalaya {
    fn w(&mut self, word: &str) -> NodeId { self.intern(word).unwrap() }
    fn r(&mut self, role: &str) -> NodeId { self.role(role).unwrap() }
    fn v(&self, name: &str) -> NodeId { self.vocabulary_id(name).unwrap() }
    fn value(&mut self, role: NodeId, text: &str) -> Result<NodeId, TakalayaError> {
        if takes_vocabulary_value(role) && let Some(id) = self.vocabulary_id(text) {
            return Ok(id);
        }
        self.intern(text) // une valeur fermée inconnue devient un mot : takalaya la refusera (NotInVocabulary)
    }
    fn value_id(&self, role: NodeId, text: &str) -> Option<NodeId> {
        if takes_vocabulary_value(role) { self.vocabulary_id(text) } else { self.id(text) }
    }
    fn parts_s(&mut self, parts: &[(&str, &str)]) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        let mut ids = Vec::with_capacity(parts.len());
        for (role, part) in parts {
            let role = self.role(role)?;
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

    fn accumulate_s(&mut self, source: &str, role: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = self.role(role)?;
        let target = self.value(role, target)?;
        self.accumulate(source, role, target, count)
    }
    fn assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        self.accumulate_s(source, "assoc", target, count)
    }
    fn replace_assoc_s(&mut self, source: &str, target: &str, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let target = self.intern(target)?;
        self.replace(source, takalaya::ASSOC, target, count)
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
            ids.push((self.role(role)?, *part));
        }
        self.event(verb, &ids)
    }
    fn group_s(&mut self, noun: &str, parts: &[(&str, &str)]) -> Result<NodeId, TakalayaError> {
        let noun = self.intern(noun)?;
        let parts = self.parts_s(parts)?;
        self.group(noun, &parts)
    }
    fn quantity_s(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, TakalayaError> {
        let unit = self.intern(unit)?;
        let number = self.number(value)?;
        let cmp = match cmp { Some(cmp) => Some(self.value(takalaya::CMP, cmp)?), None => None };
        self.quantity(unit, number, cmp)
    }
    fn accumulate_q_s(&mut self, source: &str, role: &str, quantity: NodeId, count: Count) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = self.role(role)?;
        self.accumulate(source, role, quantity, count)
    }
    fn link_derived_s(&mut self, source: &str, role: &str, target: &str, confidence: f32) -> Result<(), TakalayaError> {
        let source = self.intern(source)?;
        let role = self.role(role)?;
        let target = self.intern(target)?;
        self.link_derived(source, role, target, confidence)
    }
    fn set_motif_s(&mut self, roles: &[&str], confidence: f32) -> Result<(), TakalayaError> {
        let roles: Vec<NodeId> = roles.iter().map(|role| self.role(role)).collect::<Result<_, _>>()?;
        self.set_motif(&roles, None, confidence);
        Ok(())
    }
    fn set_motif_for_s(&mut self, roles: &[&str], head: &str, confidence: f32) -> Result<(), TakalayaError> {
        let roles: Vec<NodeId> = roles.iter().map(|role| self.role(role)).collect::<Result<_, _>>()?;
        let head = self.intern(head)?;
        self.set_motif(&roles, Some(head), confidence);
        Ok(())
    }
    fn add_provenance_s(&mut self, compound: NodeId, doc: &str) -> Result<(), TakalayaError> {
        let doc = self.intern(doc)?;
        self.add_provenance(compound, doc);
        Ok(())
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
    fn find_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<NodeId> {
        self.find(self.id(head)?, &self.parts_r(parts)?)
    }
    fn matching_s(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId> {
        let head = match head { Some(head) => match self.id(head) { Some(id) => Some(id), None => return Vec::new() }, None => None };
        let Some(parts) = self.parts_r(parts) else { return Vec::new() };
        let forbidden: Vec<(NodeId, NodeId)> = forbidden.iter().filter_map(|pair| self.parts_r(&[*pair]).map(|ids| ids[0])).collect();
        let Some(natures) = natures.iter().map(|nature| self.vocabulary_id(nature)).collect::<Option<Vec<_>>>() else { return Vec::new() };
        self.matching(head, &parts, &forbidden, &natures)
    }
    fn question_s(&self, head: &str, parts: &[(&str, &str)]) -> Option<Skeleton> {
        Some(Skeleton::canonical(&LAYOUT, self.id(head)?, &self.parts_r(parts)?))
    }
    fn is_s(&self, word: &str, nature: &str) -> bool {
        match (self.id(word), self.vocabulary_id(nature)) { (Some(id), Some(nature)) => self.is(id, nature), _ => false }
    }
    fn is_id_s(&self, node: NodeId, nature: &str) -> bool {
        self.vocabulary_id(nature).is_some_and(|nature| self.is(node, nature))
    }
    fn members_s(&self, nature: &str) -> Vec<&str> {
        let Some(nature) = self.vocabulary_id(nature) else { return Vec::new() };
        let mut names: Vec<&str> = self.members(nature).into_iter().filter_map(|id| self.name(id)).collect();
        names.sort();
        names
    }
    fn occurrences_s(&self, text: &str, role: &str) -> Vec<NodeId> {
        let Some(role) = self.vocabulary_id(role) else { return Vec::new() };
        match self.value_id(role, text) { Some(id) => self.occurrences(id, role), None => Vec::new() }
    }
    fn participants_s(&self, compound: NodeId) -> Vec<(&str, String)> {
        self.parts(compound).into_iter().map(|(role, part)| (self.name(role).unwrap_or("?"), self.render(part))).collect()
    }
    fn detours_s(&self, compound: NodeId) -> Vec<(&str, String)> {
        self.detours(compound).into_iter().map(|(role, part)| (self.name(role).unwrap_or("?"), self.render(part))).collect()
    }
    fn top_level_s(&self, verb: &str) -> Vec<NodeId> {
        self.id(verb).map(|verb| self.top_level(verb)).unwrap_or_default()
    }
    fn tense_s(&self, compound: NodeId) -> Option<&str> { self.name(self.tense(compound)?) }
    fn modality_s(&self, compound: NodeId) -> Option<&str> { self.name(self.modality(compound)?) }
    fn quantifier_s(&self, group: NodeId) -> Option<&str> { self.name(self.quantifier(group)?) }
    fn numeric_s(&self, text: &str) -> Option<f64> { self.numeric(self.id(text)?) }
    fn quantities_s(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>, Count)> {
        let (Some(source), Some(role)) = (self.id(source), self.vocabulary_id(role)) else { return Vec::new() };
        self.quantities(source, role).into_iter()
            .filter_map(|(value, unit, cmp, count)| Some((value, self.name(unit)?, cmp.and_then(|cmp| self.name(cmp)), count))).collect()
    }
    fn mean_quantity_s(&self, source: &str, role: &str) -> Option<(f64, &str)> {
        let (mean, unit) = self.mean_quantity(self.id(source)?, self.vocabulary_id(role)?)?;
        Some((mean, self.name(unit)?))
    }
    fn motifs_s(&self) -> Vec<(Vec<&str>, Option<&str>, f32)> {
        let mut named: Vec<(Vec<&str>, Option<&str>, f32)> = self.motifs().into_iter()
            .map(|(roles, head, confidence)| (roles.iter().map(|&role| self.name(role).unwrap_or("?")).collect(), head.and_then(|head| self.name(head)), confidence)).collect();
        named.sort_by(|a, b| a.0.cmp(&b.0));
        named
    }
    fn derived_ids_s(&self, source: NodeId, role: &str) -> Vec<(NodeId, f32)> {
        self.vocabulary_id(role).map(|role| self.derived(source, role)).unwrap_or_default()
    }
    fn provenance_s(&self, compound: NodeId) -> Vec<&str> {
        self.provenance(compound).iter().filter_map(|&doc| self.name(doc)).collect()
    }
    fn sounds_like_s(&self, word: &str) -> Vec<&str> {
        let Some(id) = self.id(word) else { return Vec::new() };
        let mut names: Vec<&str> = self.sounds_like(id).into_iter().filter_map(|id| self.name(id)).collect();
        names.sort();
        names
    }
    fn neighborhood_s(&self, word: &str, hops: usize, max_nodes: usize) -> Subgraph {
        self.neighborhood(self.id(word).unwrap_or(0), hops, max_nodes)
    }
}

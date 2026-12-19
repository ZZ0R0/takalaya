//! Le pont PyO3 (étape 10, B10.1) : une classe `Takalaya` Python qui enveloppe LA FAÇADE, jamais `Memory`.
use crate::{Families, Takalaya, TakalayaError};
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

create_exception!(takalaya, TakalayaException, PyException);

impl From<TakalayaError> for PyErr {
    fn from(error: TakalayaError) -> PyErr {
        TakalayaException::new_err(error.to_string())
    }
}

#[pyclass(name = "Takalaya")]
pub struct PyTakalaya(Takalaya);

#[pymethods]
impl PyTakalaya {
    /// `Takalaya("fr", structure=0, stats=1, nature=2, derived=3)` : la langue des textes et les familles (D55, D58),
    /// sans valeur par défaut.
    #[new]
    #[pyo3(signature = (lang_name, *, structure, stats, nature, derived))]
    fn new(lang_name: &str, structure: u8, stats: u8, nature: u8, derived: u8) -> Self {
        PyTakalaya(Takalaya::new(lang_name, Families { structure, stats, nature, derived }))
    }
    /// Les familles de la base, par leur nom.
    fn families(&self) -> std::collections::HashMap<&'static str, u8> {
        let families = self.0.families();
        [("structure", families.structure), ("stats", families.stats), ("nature", families.nature), ("derived", families.derived)].into_iter().collect()
    }
    // ── écrire et lire, par ids (D56 : Cortex résout les chaînes, puis n'utilise que des ids) ──
    fn intern(&mut self, text: &str) -> PyResult<u32> {
        Ok(self.0.intern(text)?)
    }
    fn id(&self, text: &str) -> Option<u32> {
        self.0.id(text)
    }
    fn role(&mut self, name: &str) -> PyResult<u32> {
        Ok(self.0.role(name)?)
    }
    fn vocabulary_id(&self, name: &str) -> Option<u32> {
        self.0.vocabulary_id(name)
    }
    fn candidates(&self, lang_name: &str, text: &str) -> Vec<(u32, u32)> {
        self.0.candidates(lang_name, text).to_vec()
    }
    fn name(&self, node_id: u32) -> Option<String> {
        self.0.name(node_id).map(str::to_string)
    }
    fn render(&self, node_id: u32) -> String {
        self.0.render(node_id)
    }
    fn accumulate(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.accumulate(source, role, target, count)?)
    }
    fn replace(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.replace(source, role, target, count)?)
    }
    fn event(&mut self, verb: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.event(verb, &parts)?)
    }
    fn group(&mut self, noun: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.group(noun, &parts)?)
    }
    /// Une famille LIBRE : une famille déclarée est refusée.
    fn accumulate_in_family(&mut self, source: u32, family: u8, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.accumulate_in_family(source, family, role, target, count)?)
    }
    fn night(&mut self) -> String {
        format!("{:?}", self.0.night())
    }
    fn weight(&self, source: u32, role: u32, target: u32) -> Option<u32> {
        self.0.weight(source, role, target)
    }
    fn weight_all(&self, source: u32, target: u32) -> Option<u32> {
        self.0.weight_all(source, target)
    }
    fn pmi(&self, source: u32, role: u32, target: u32) -> Option<f32> {
        self.0.pmi(source, role, target)
    }
    fn links(&self, source: u32, role: u32) -> Vec<(u32, u32)> {
        self.0.links(source, role)
    }
    fn links_all(&self, source: u32) -> Vec<(u32, u32)> {
        self.0.links_all(source)
    }
    fn weight_in_family(&self, source: u32, family: u8, role: u32, target: u32) -> Option<u32> {
        self.0.weight_in_family(source, family, role, target)
    }
    fn links_in_family(&self, source: u32, family: u8, role: u32) -> Vec<(u32, u32)> {
        self.0.links_in_family(source, family, role)
    }
    fn closests(&self, source: u32) -> Vec<(u32, f32)> {
        self.0.closests(source)
    }
    fn matching(&self, head: Option<u32>, parts: Vec<(u32, u32)>, forbidden: Vec<(u32, u32)>, natures: Vec<u32>) -> Vec<u32> {
        self.0.matching(head, &parts, &forbidden, &natures)
    }
    /// PIÈGE : `is` est un mot-clé Python — exposé sous `has_nature`.
    #[pyo3(name = "has_nature")]
    fn is(&self, node_id: u32, nature: u32) -> bool {
        self.0.is(node_id, nature)
    }
    fn resolve(&self, node_id: u32) -> u32 {
        self.0.resolve(node_id)
    }
    fn notion_count(&self) -> usize {
        self.0.notion_count()
    }
    fn global_links_count(&self) -> usize {
        self.0.global_links_count()
    }
    fn to_text(&self) -> String {
        self.0.to_text()
    }
    fn save(&self, path: &str) -> PyResult<()> {
        Ok(self.0.save(std::path::Path::new(path))?)
    }
    #[staticmethod]
    fn load(path: &str) -> PyResult<Self> {
        Ok(PyTakalaya(Takalaya::load(std::path::Path::new(path))?))
    }
}

/// PIÈGE : le nom du module Python doit être le nom de la crate.
#[pymodule]
fn takalaya(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyTakalaya>()?;
    module.add("TakalayaError", module.py().get_type::<TakalayaException>())?;
    Ok(())
}
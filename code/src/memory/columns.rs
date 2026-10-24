use super::*;



impl Memory {
    // dans impl Memory
    /// set_numeric — À quoi ça sert : ranger la valeur d'une notion-nombre, à côté du graphe.
    /// Exemple : `set_numeric(71, 20.0)`, où 71 est la notion « 20 » ; puis `numeric(71)` rend `Some(20.0)`.
    /// Ce qu'elle fait : `self.numbers.insert(node_id, value);` — une seconde valeur remplace la première.
    pub fn set_numeric(&mut self, node_id: NodeId, value: f64) {
        self.numbers.insert(node_id, value);
    }

    // dans impl Memory
    /// numeric — À quoi ça sert : relire la valeur d'une notion-nombre.
    /// Exemple : `numeric(71)` rend `Some(20.0)` ; sur l'id de « chat », rien.
    /// Ce qu'elle fait : rend `self.numbers.get(&node_id).copied()` (`copied` : un `f64` se copie, on ne rend pas de référence).
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.numbers.get(&node_id).copied()
    }
}
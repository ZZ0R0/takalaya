//! Les schémas et leurs règles (étape 11, takalaya V3 : F3, F4 ; D67, D68). Le vocabulaire d'un corpus (ses types, ses rôles) est
//! fait de nœuds d'un calque de schéma ; ses règles sont des arêtes de la famille nature entre ces nœuds ; takalaya les vérifie à
//! l'écriture et refuse ce qui les viole par une `SchemaError`, fusionnée dans `TakalayaError` (D33, D37).
//!
//! Pas 2 : les deux points de vérification existent (appelés par `create_calque`, `put_in`, `compound_in`) et ne refusent rien —
//! aucun schéma n'existe encore. Le pas 4 y met les règles.
use crate::{NodeId, Takalaya, TakalayaError};

impl Takalaya {
    /// check_contains — À quoi ça sert : la règle « un calque de ce type peut contenir ce type » (D68), vérifiée avant de ranger un
    /// membre ou de créer un sous-calque. Pas 2 : rien n'est refusé.
    /// Exemple (pas 4) : `python_fichier →contient→ python_fonction` : ranger un calque `prose_article` dans un fichier est refusé.
    /// Ce qu'elle fait, à ce pas : rend `Ok(())`.
    pub(crate) fn check_contains(&self, _calque_node_id: NodeId, _member_type_node_id: NodeId) -> Result<(), TakalayaError> {
        Ok(())
    }

    /// check_compound — À quoi ça sert : les règles d'un composé écrit dans un calque (D68). Pas 2 : rien n'est refusé.
    /// Exemple (pas 4) : le rôle `paramètre` de `schéma:python` est refusé dans un calque `prose_article`.
    /// Ce qu'elle fait, à ce pas : rend `Ok(())`.
    pub(crate) fn check_compound(&self, _calque_node_id: NodeId, _head_node_id: NodeId, _parts: &[(NodeId, NodeId)]) -> Result<(), TakalayaError> {
        Ok(())
    }
}

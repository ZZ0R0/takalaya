//! Le VOCABULAIRE de la façade : les 69 réservés (les 55 de l'étape 2, puis les 11 du noyau V3, D62, puis les 3 de D74 et D75) — ids par construction (D51, D52, D54). Aucune famille ici (D58) :
//! les numéros de famille appartiennent à la base, choisis par celui qui la remplit (`Families`, dans le `Layout`).
//! `memory/` ne connaît rien de tout ça : il reçoit des numéros.
use crate::{NodeId, LangId};

// ── le SENS du compte d'une arête, par FONCTION de famille (D57, D58) — memory/ range un u32, la façade sait ce
//    qu'il vaut ; le numéro de chaque famille se lit dans `Families`, jamais ici :
//    families.structure : sur l'arête de tête (rôle KIND), le nombre d'occurrences du composé ; sur une partie, toujours 1.
//    families.stats     : le nombre d'occurrences de « source →rôle→ cible » (projection des composés + accumulate).
//    families.nature    : toujours 1 (un fait posé : « army est une notion »).
//    families.derived   : des millièmes de confiance (0,85 → 850), posés par la nuit, lus par `derived` en flottant.
//    une famille libre  : ce que le remplisseur a décidé ; takalaya ne l'interprète pas.

// ── les réservés : ids PAR CONSTRUCTION (Takalaya::new() les interne en premier, dans cet ordre)
// rôles 1..=20
pub const KIND: NodeId = 1;
pub const ASSOC: NodeId = 2;
pub const IS_A: NodeId = 3;
pub const EST: NodeId = 4;
pub const DENOTE: NodeId = 5;
pub const DE: NodeId = 6;
pub const TRADUIT: NodeId = 7;
pub const SIMILAIRE: NodeId = 8;
pub const INSTANCE: NodeId = 9;
pub const EXCEPTION: NodeId = 10;
pub const POLARITE: NodeId = 11;
pub const MODALITE: NodeId = 12;
pub const TEMPS: NodeId = 13;
pub const ASPECT: NodeId = 14;
pub const QUANT: NodeId = 15;
pub const VALEUR: NodeId = 16;
pub const CMP: NodeId = 17;
pub const CONTEXTE: NodeId = 18;
pub const TETE: NodeId = 19;
pub const ATTRIBUT: NodeId = 20;
pub const ROLE_COUNT: NodeId = 20;
pub const RESERVE: NodeId = 21;
pub const NOTION: NodeId = 22;
pub const COMPOSE: NodeId = 23;
pub const EVENEMENT: NodeId = 24;
pub const GROUPE: NodeId = 25;
pub const QUANTITE: NodeId = 26;
pub const NOMBRE: NodeId = 27;
pub const ROLE: NodeId = 28;
pub const INDIVIDU: NodeId = 29;
pub const SCHEMA: NodeId = 30;
pub const MOTIF: NodeId = 31;
pub const LANGUE: NodeId = 32;
pub const VERBE: NodeId = 33;
pub const NOM: NodeId = 34;
pub const UNITE: NodeId = 35;
// portée (étape 4) 36..=46
pub const NON: NodeId = 36;
pub const POSSIBLE: NodeId = 37;
pub const OBLIGATOIRE: NodeId = 38;
pub const SOUHAITABLE: NodeId = 39;
pub const PASSE: NodeId = 40;
pub const FUTUR: NodeId = 41;
pub const EN_COURS: NodeId = 42;
pub const TOUS: NodeId = 43;
pub const CERTAINS: NodeId = 44;
pub const AUCUN: NodeId = 45;
pub const LA_PLUPART: NodeId = 46;
// comparateurs (étape 4) 47..=52
pub const EGAL: NodeId = 47;
pub const SUP: NodeId = 48;
pub const INF: NodeId = 49;
pub const ENVIRON: NodeId = 50;
pub const SUP_EGAL: NodeId = 51;
pub const INF_EGAL: NodeId = 52;
// rôles de comparaison 53..=55
pub const SUPERIEUR: NodeId = 53;
pub const INFERIEUR: NodeId = 54;
pub const AXE: NodeId = 55;
// le noyau V3 (étape 11, D62) 56..=66 : les calques, la portée, le rang, les règles des schémas
pub const DANS: NodeId = 56; //       rôle : « ce nœud est dans ce calque » (famille nature) ; la partie d'ancrage d'un composé (D64)
pub const TYPE: NodeId = 57; //       rôle : « ce calque (ce nœud) a ce type » ; et la nature « est un type d'un schéma » (D67)
pub const IMPORTE: NodeId = 58; //    rôle : « ce calque voit aussi les noms de celui-ci » (D65)
pub const RANG: NodeId = 59; //       rôle : « ce rôle est un rang de celui-ci » : argument#2 →rang→ argument (D66)
pub const CALQUE: NodeId = 60; //     nature : « ce nœud est un calque » (D63)
pub const ALIAS: NodeId = 61; //      rôle : l'identité entre deux nœuds de deux calques (D49, posée par la nuit ou par Cortex)
pub const CONTIENT: NodeId = 62; //   règle : un calque de ce type peut contenir ce type (D68)
pub const ACCEPTE: NodeId = 63; //    règle : un composé de cette tête accepte ce rôle
pub const VERS: NodeId = 64; //       règle : la cible de ce rôle a ce type
pub const UNIQUE: NodeId = 65; //     règle : ce rôle, une fois au plus
pub const ORDONNE: NodeId = 66; //    règle : ce rôle, avec un rang seulement
// la portée réglée par le schéma (D75) 67..=68 et l'occurrence (D74) 69
pub const INVISIBLE_DEPUIS: NodeId = 67; // règle : un calque de ce type n'est pas vu depuis un calque de ce type (ou de tout type : `calque`) qu'il contient
pub const PUIS: NodeId = 68; //       règle : après un calque de ce type, la recherche d'un nom va à ce calque, puis s'arrête
pub const OCTET: NodeId = 69; //      rôle : la partie qui distingue une occurrence lue dans un texte (l'octet où elle commence, D74)
pub const RESERVED_COUNT: NodeId = 69;

/// is_reserved_role — À quoi ça sert : « ce réservé est-il un rôle ? » : `Takalaya::new` déclare `rôle` les rôles réservés.
/// Exemple : `is_reserved_role(1)` (kind) vrai ; `is_reserved_role(22)` (notion) faux ; `is_reserved_role(56)` (dans) vrai ;
/// `is_reserved_role(60)` (calque, une nature) faux ; `is_reserved_role(69)` (octet) vrai. Ce qu'elle fait : les plages 1..=20,
/// 53..=59 et 61..=69.
pub fn is_reserved_role(node_id: NodeId) -> bool {
    (1..=ROLE_COUNT).contains(&node_id) || (SUPERIEUR..=RANG).contains(&node_id) || (ALIAS..=OCTET).contains(&node_id)
}

/// is_rule_role — À quoi ça sert : les sept sortes de règle d'un schéma (les cinq de D68, les deux de la portée, D75), les seules
/// que `add_rule` écrit.
/// Exemple : `is_rule_role(ACCEPTE)` vrai ; `is_rule_role(PUIS)` vrai ; `is_rule_role(DANS)` faux ; `is_rule_role(OCTET)` faux.
/// Ce qu'elle fait : la plage 62..=68.
pub fn is_rule_role(node_id: NodeId) -> bool {
    (CONTIENT..=PUIS).contains(&node_id)
}


pub const VOCABULARY: LangId = 0;
pub const VOCABULARY_NAME: &str = "vocabulaire";

pub fn takes_vocabulary_value(role_node_id: NodeId) -> bool {
 matches!(role_node_id, POLARITE | MODALITE | TEMPS | ASPECT | QUANT | CMP)
}
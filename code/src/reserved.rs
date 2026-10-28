//! Le VOCABULAIRE du moteur : les 39 réservés (D84, D87) — ce que takalaya écrit ou lit par son id, ids par construction (D51, D52, D54).
//! Aucune famille ici (D58) : les numéros de famille appartiennent à la base, choisis par celui qui la remplit (`Families`, dans le
//! `Layout`). `memory/` ne connaît rien de tout ça : il reçoit des numéros.
//!
//! Le vocabulaire d'un corpus (la prose : polarité, temps, is_a… ; Python : fonction, paramètre…) n'est PAS ici : ce sont des données
//! d'un calque de schéma (D67, D84), que le moteur lit à travers ses règles (D79) et ses offices (D83).
use crate::{LangId, NodeId};

// ── le SENS du compte d'une arête, par FONCTION de famille (D57, D58) — memory/ range un u32, la façade sait ce
//    qu'il vaut ; le numéro de chaque famille se lit dans `Families`, jamais ici :
//    families.structure : sur l'arête de tête (rôle KIND), le nombre d'occurrences du composé ; sur une partie, toujours 1.
//    families.stats     : le nombre d'occurrences de « source →rôle→ cible » (projection des composés + accumulate).
//    families.nature    : toujours 1 (un fait posé : « army est une notion »).
//    families.derived   : des millièmes de confiance (0,85 → 850), posés par la nuit, lus par `derived` en flottant.
//    une famille libre  : ce que le remplisseur a décidé ; takalaya ne l'interprète pas.

// ── les réservés : ids PAR CONSTRUCTION (Takalaya::new() les interne en premier, dans l'ordre de `RESERVED`, lib.rs)
// le squelette 1..=7
pub const KIND: NodeId = 1; //            rôle : la tête d'un composé (`Layout.kind`)
pub const EST: NodeId = 2; //             rôle : la nature d'un nœud (famille nature) ; l'héritage entre entrées de schéma (D81)
pub const RESERVE: NodeId = 3; //         nature : « ce nœud est un réservé »
pub const NOTION: NodeId = 4; //          nature : un nœud créé par le tampon (`intern`, `role`, `declare_type`…)
pub const COMPOSE: NodeId = 5; //         nature déduite : un nœud qui a une tête (`is(x, composé)`)
pub const ROLE: NodeId = 6; //            nature : un rôle
pub const NOMBRE: NodeId = 7; //          nature : un nombre (`number`, l'octet de D74, le rang de D66, les bornes d'une règle)
// les calques 8..=14
pub const CALQUE: NodeId = 8; //          nature : « ce nœud est un calque » (D63) — un type, un rôle d'un schéma en sont (D80)
pub const TYPE: NodeId = 9; //            rôle : « ce calque (ce nœud) a ce type » ; et la nature « est un type d'un schéma » (D67)
pub const SCHEMA: NodeId = 10; //         le type des calques de schéma (D67)
pub const DANS: NodeId = 11; //           rôle : « ce nœud est dans ce calque » (famille nature) ; la partie d'ancrage d'un composé (D64)
pub const IMPORTE: NodeId = 12; //        rôle : « ce calque voit aussi les noms de celui-ci » (D65)
pub const RANG: NodeId = 13; //           rôle : « ce rôle est un rang de celui-ci » : argument#2 →rang→ argument (D66)
pub const OCTET: NodeId = 14; //          rôle : la partie qui distingue une occurrence lue dans un texte (D74, `Layout.occurrence`)
// ce que la nuit écrit, famille dérivée 15..=17
pub const SIMILAIRE: NodeId = 15; //      rôle « ≈ » : les plus proches d'une notion (lus par `step`, `fill`, `compare`)
pub const INSTANCE: NodeId = 16; //       rôle : un schéma induit →instance→ une de ses phrases
pub const EXCEPTION: NodeId = 17; //      rôle : un cas particulier →exception→ le schéma qu'il contredit
// les règles comme nœuds (D79) 18..=23 : la tête et les parties
pub const REGLE: NodeId = 18; //          la tête d'une règle (`Layout.rule` : ne se projette pas)
pub const SORTE: NodeId = 19; //          rôle : la sorte d'une règle (une des neuf ci-dessous)
pub const CIBLE: NodeId = 20; //          rôle : ce que la règle vise (un type, un rôle, une valeur, un office)
pub const AU_MOINS: NodeId = 21; //       rôle : la borne basse (un nombre)
pub const AU_PLUS: NodeId = 22; //        rôle : la borne haute (un nombre)
pub const POUR: NodeId = 23; //           rôle : la valeur d'un office qui en a une (la négation : `pour: non`)
// les neuf sortes de règle (D82) 24..=32
pub const CONTIENT: NodeId = 24; //       un calque de ce type peut contenir ce type (au plus n)
pub const ACCEPTE: NodeId = 25; //        un composé de ce type accepte ce rôle (entre m et n fois)
pub const ORDONNE: NodeId = 26; //        comme accepte, avec un rang seulement
pub const VERS: NodeId = 27; //           la cible de ce rôle a ce type
pub const PARMI: NodeId = 28; //          la cible de ce rôle est une de ces valeurs (les valeurs fermées)
pub const INVISIBLE_DEPUIS: NodeId = 29; // un calque de ce type n'est pas vu depuis un calque de ce type (ou de tout type : `calque`) qu'il contient
pub const PUIS: NodeId = 30; //           après un calque de ce type, la recherche d'un nom va à ce calque, puis s'arrête (D75)
pub const PAR_TETE: NodeId = 31; //       un composé dont la tête a cette nature a la nature réglée (événement ← verbe)
pub const OFFICE: NodeId = 32; //         ce rôle joue cet office (D83)
// les six offices (D83) 33..=38
pub const OFFICE_NEGATION: NodeId = 33; //   la paire (rôle, valeur) qui nie un composé
pub const OFFICE_HYPERONYME: NodeId = 34; // le rôle « est une sorte de » (la montée de `fill`, les schémas de la nuit, `compare`)
pub const OFFICE_SUPERIEUR: NodeId = 35; //  le rôle du plus grand d'une comparaison lue (`compare`)
pub const OFFICE_INFERIEUR: NodeId = 36; //  le rôle du plus petit
pub const OFFICE_AXE: NodeId = 37; //        le rôle de l'axe de la comparaison
pub const OFFICE_MESURE: NodeId = 38; //     le rôle qui porte le nombre d'une quantité (`compare`, `quantities`)
// la dixième sorte de règle (D87) 39 : après les offices, pour que les 38 premiers ids ne bougent pas
pub const RENDU: NodeId = 39; //          comment s'écrit un nœud de ce type : `règle{sorte: rendu, pour: «gabarit», dans: T}`
pub const RESERVED_COUNT: NodeId = 39;

/// is_reserved_role — À quoi ça sert : « ce réservé est-il un rôle ? » : `Takalaya::new` déclare `rôle` les rôles réservés.
/// Exemple : `is_reserved_role(KIND)` vrai ; `is_reserved_role(NOTION)` faux ; `is_reserved_role(DANS)` vrai ; `is_reserved_role(CALQUE)`
/// faux ; `is_reserved_role(SORTE)` vrai ; `is_reserved_role(CONTIENT)` faux (une sorte est une valeur de la partie `sorte`).
/// Ce qu'elle fait : `kind`, `est`, `type`, les quatre rôles des calques (11..=14), les trois de la nuit (15..=17), les cinq parties d'une
/// règle (19..=23) : 15 rôles.
pub fn is_reserved_role(node_id: NodeId) -> bool {
    matches!(node_id, KIND | EST | TYPE) || (DANS..=EXCEPTION).contains(&node_id) || (SORTE..=POUR).contains(&node_id)
}

/// is_rule_sort — À quoi ça sert (D82, D87) : les dix sortes de règle, les seules que `write_rule` écrit.
/// Exemple : `is_rule_sort(ACCEPTE)` vrai ; `is_rule_sort(PUIS)` vrai ; `is_rule_sort(RENDU)` vrai ; `is_rule_sort(DANS)` faux ;
/// `is_rule_sort(OFFICE_AXE)` faux.
/// Ce qu'elle fait : la plage 24..=32, et `rendu` (39).
pub fn is_rule_sort(node_id: NodeId) -> bool {
    (CONTIENT..=OFFICE).contains(&node_id) || node_id == RENDU
}

/// is_office — À quoi ça sert (D83) : les six offices, les seules cibles d'une règle `office`.
/// Exemple : `is_office(OFFICE_NEGATION)` vrai ; `is_office(OFFICE)` faux (c'est la sorte).
/// Ce qu'elle fait : la plage 33..=38.
pub fn is_office(node_id: NodeId) -> bool {
    (OFFICE_NEGATION..=OFFICE_MESURE).contains(&node_id)
}

/// is_kernel — À quoi ça sert : « ce nœud est-il du noyau ? » : un rôle du noyau (`dans`, `octet`, `type`…) passe toujours la
/// vérification d'un schéma — l'ancrage `dans` est dans chaque composé écrit dans un calque.
/// Exemple : `is_kernel(DANS)` vrai ; `is_kernel(OCTET)` vrai ; `is_kernel(RENDU)` vrai ; `is_kernel(40)` faux (le premier nœud d'une
/// base neuve).
/// Ce qu'elle fait : vrai pour un id de 1 à `RESERVED_COUNT`.
pub fn is_kernel(node_id: NodeId) -> bool {
    (1..=RESERVED_COUNT).contains(&node_id)
}

pub const VOCABULARY: LangId = 0;
pub const VOCABULARY_NAME: &str = "vocabulaire";

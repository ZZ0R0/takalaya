//! Étape 11, pas 9 (D79 à D85) : les règles et les réservés propres à chaque type d'objet — T11.25 à T11.29.
//! Les tests jouent Cortex : ils résolvent leurs chaînes, puis appellent l'API par ids (D56). Le schéma inconnu du code
//! (`schéma:recette`) est écrit par l'API seule : aucune ligne de Rust ne lui est propre.
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use takalaya::memory::Skeleton;
use takalaya::reserved::*;
use takalaya::schema::{RuleSpec, SchemaError};
use takalaya::walk::{compare, fill, Cursors, Ordering3, Verdict};
use takalaya::{Families, NodeId, Takalaya, TakalayaError};

/// La règle d'une écriture refusée par le schéma, pour lire les assertions.
fn schema_error(error: SchemaError) -> Result<(NodeId, bool), TakalayaError> {
    Err(TakalayaError::Schema(error))
}

// ═══════════════════════════════ T11.25 — la règle est un nœud (D79) ═══════════════════════════════

/// T11.25 — `fonction` contient `fonction`, `dossier` contient `dossier` : des règles-nœuds, aucune arête réflexive (D13 intact) ; la
/// même règle écrite deux fois est un seul nœud ; une règle ne se projette pas ; retirée, réactivée ; un dossier dans une fonction est
/// refusé ; les refus d'une règle mal formée n'écrivent rien.
#[test]
fn t11_25_a_rule_is_a_node() {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = t.declare_schema("schéma:python").unwrap();
    let (dossier, fichier, fonction, variable) = (
        t.declare_type(python, "dossier").unwrap(),
        t.declare_type(python, "fichier").unwrap(),
        t.declare_type(python, "fonction").unwrap(),
        t.declare_type(python, "variable").unwrap(),
    );
    assert!(t.is(fonction, CALQUE) && t.is(fonction, TYPE));                         // D80 : un type est un calque
    let links_before = t.global_links_count();
    let fonction_in_fonction = t.add_rule(fonction, CONTIENT, fonction).unwrap();
    let rule = t.rule(fonction_in_fonction).unwrap();
    assert_eq!((rule.anchor, rule.spec.sort, rule.spec.target, rule.count), (fonction, CONTIENT, Some(fonction), 1));
    assert_eq!(t.head(fonction_in_fonction), Some(REGLE));
    let mut parts = t.parts(fonction_in_fonction);
    parts.sort_unstable();
    assert_eq!(parts, vec![(DANS, fonction), (SORTE, CONTIENT), (CIBLE, fonction)]);     // les arêtes partent de la règle
    assert!(t.memory().links(fonction, FAMILIES.nature, CONTIENT).is_empty());        // aucune arête fonction →contient→ fonction
    assert_eq!(t.calque_parent(fonction_in_fonction), Some(fonction));                 // rangée dans le calque du type qu'elle règle
    // la même règle écrite deux fois : un seul nœud, rien d'alloué, compte inchangé
    let allocated = t.allocated();
    assert_eq!(t.add_rule(fonction, CONTIENT, fonction).unwrap(), fonction_in_fonction);
    assert_eq!((t.allocated(), t.compound_count(fonction_in_fonction)), (allocated, Some(1)));
    // une règle ne se projette pas : le profil n'a pas bougé
    assert_eq!(t.global_links_count(), links_before);
    assert_eq!(t.weight(fonction, CIBLE, REGLE), None);
    // les règles complètes de Python : un dossier contient des dossiers et des fichiers, une fonction des fonctions et des variables
    for (container, contained) in [(dossier, dossier), (dossier, fichier), (fichier, fonction), (fonction, variable)] {
        t.add_rule(container, CONTIENT, contained).unwrap();
    }
    assert_eq!(t.rules_of(fonction).len(), 2);                                          // se compte
    let poc = t.create_calque(None, dossier, "poc").unwrap();
    let ingestion = t.create_calque(Some(poc), dossier, "ingestion").unwrap();          // un dossier dans un dossier
    let dates = t.create_calque(Some(ingestion), fichier, "dates.py").unwrap();
    let est_date = t.create_calque(Some(dates), fonction, "est_date").unwrap();
    let interne = t.create_calque(Some(est_date), fonction, "interne").unwrap();        // une fonction dans une fonction
    t.intern_in_calque(interne, "x", Some(variable)).unwrap();
    let before = t.allocated();
    assert_eq!(t.create_calque(Some(est_date), dossier, "intrus"),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: fonction, member_type: dossier })));
    assert_eq!(t.allocated(), before);
    // retirée : la règle ne vaut plus (un fichier dans une fonction reste refusé : `variable` est encore listée), réécrite : le même id
    t.retire_rule(fonction_in_fonction).unwrap();
    assert_eq!(t.rule(fonction_in_fonction).unwrap().count, 0);
    assert_eq!(t.rules_of(fonction).len(), 1);
    assert_eq!(t.create_calque(Some(est_date), fonction, "autre").map(|_| ()),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: fonction, member_type: fonction })));
    assert_eq!(t.add_rule(fonction, CONTIENT, fonction).unwrap(), fonction_in_fonction);
    t.create_calque(Some(est_date), fonction, "autre").unwrap();
    // les refus d'une règle mal formée, sans rien allouer
    let before = t.allocated();
    assert_eq!(t.add_rule(fonction, DANS, variable), Err(TakalayaError::NotARule(DANS)));
    assert_eq!(t.write_rule(fonction, &RuleSpec::new(OFFICE).target(variable)), Err(TakalayaError::Schema(SchemaError::NotAnOffice(variable))));
    assert_eq!(t.add_rule(fonction, VERS, OFFICE_NEGATION), Err(TakalayaError::NotARule(VERS)));
    assert_eq!(t.write_rule(fonction, &RuleSpec::new(ACCEPTE).target(variable).at_least(3).at_most(2)),
        Err(TakalayaError::Schema(SchemaError::BadBounds { at_least: 3, at_most: 2 })));
    let army = t.intern("army").unwrap();
    assert_eq!(t.add_rule(army, CONTIENT, variable), Err(TakalayaError::NotACalque(army)));
    assert_eq!(t.allocated(), before + 1);                                              // army, rien d'autre
    assert_eq!(t.retire_rule(army), Err(TakalayaError::NotARule(army)));
}

// ═══════════════════════════════ T11.26 — un corpus inconnu du code : schéma:recette ═══════════════════════════════

/// Les ids de `schéma:recette`, écrit par l'API seule.
struct Recette {
    t: Takalaya,
    schema: NodeId,
    recette: NodeId,
    etape: NodeId,
    ingredient: NodeId,
    action: NodeId,
    ingredient_utilise: NodeId,
    temps_de_cuisson: NodeId,
    statut: NodeId,
    cuisson: NodeId,
    sorte_de: NodeId,
    plus_long: NodeId,
    plus_court: NodeId,
    duree: NodeId,
    four: NodeId,
    poele: NodeId,
    casserole: NodeId,
    annulee: NodeId,
    au_plus_trois: NodeId,
}

/// recette_schema — `schéma:recette` : trois types (recette, étape, ingrédient) ; une étape contient des étapes ; une recette contient au
/// moins une étape et au plus deux ingrédients ; une recette a au plus 3 temps de cuisson ; une étape demande au moins une action ; le
/// rôle `cuisson`, propre aux étapes, prend ses valeurs dans {four, poêle} (casserole est déclarée, pas permise) ; `ingrédient_utilisé`
/// vise un ingrédient ; sa négation (`statut: annulée`), son hyperonyme (`sorte_de`) et sa comparaison (`plus_long`, `plus_court`,
/// `durée`) par des offices.
fn recette_schema(mut t: Takalaya) -> Recette {
    let schema = t.declare_schema("schéma:recette").unwrap();
    let (recette, etape, ingredient) =
        (t.declare_type(schema, "recette").unwrap(), t.declare_type(schema, "étape").unwrap(), t.declare_type(schema, "ingrédient").unwrap());
    let role = |t: &mut Takalaya, name: &str| t.declare_role(schema, name).unwrap();
    let (action, ingredient_utilise, temps_de_cuisson, statut) =
        (role(&mut t, "action"), role(&mut t, "ingrédient_utilisé"), role(&mut t, "temps_de_cuisson"), role(&mut t, "statut"));
    let (sorte_de, plus_long, plus_court, duree) = (role(&mut t, "sorte_de"), role(&mut t, "plus_long"), role(&mut t, "plus_court"), role(&mut t, "durée"));
    let cuisson = t.declare_role(etape, "cuisson").unwrap();                         // un rôle propre aux étapes (D80)
    let (four, poele, casserole) =
        (t.declare_value(cuisson, "four").unwrap(), t.declare_value(cuisson, "poêle").unwrap(), t.declare_value(cuisson, "casserole").unwrap());
    let annulee = t.declare_value(statut, "annulée").unwrap();
    t.write_rule(recette, &RuleSpec::new(CONTIENT).target(etape).at_least(1)).unwrap();
    t.write_rule(recette, &RuleSpec::new(CONTIENT).target(ingredient).at_most(2)).unwrap();
    t.add_rule(etape, CONTIENT, etape).unwrap();                                       // une étape contient des étapes
    let au_plus_trois = t.write_rule(recette, &RuleSpec::new(ACCEPTE).target(temps_de_cuisson).at_most(3)).unwrap();
    t.write_rule(etape, &RuleSpec::new(ACCEPTE).target(action).at_least(1)).unwrap();
    for accepted in [cuisson, ingredient_utilise, statut] {
        t.add_rule(etape, ACCEPTE, accepted).unwrap();
    }
    t.add_rule(ingredient_utilise, VERS, ingredient).unwrap();
    t.add_rule(cuisson, PARMI, four).unwrap();
    t.add_rule(cuisson, PARMI, poele).unwrap();
    t.add_rule(statut, PARMI, annulee).unwrap();
    t.declare_office(statut, OFFICE_NEGATION, Some(annulee)).unwrap();
    t.declare_office(sorte_de, OFFICE_HYPERONYME, None).unwrap();
    t.declare_office(plus_long, OFFICE_SUPERIEUR, None).unwrap();
    t.declare_office(plus_court, OFFICE_INFERIEUR, None).unwrap();
    t.declare_office(duree, OFFICE_AXE, None).unwrap();
    Recette { t, schema, recette, etape, ingredient, action, ingredient_utilise, temps_de_cuisson, statut, cuisson, sorte_de, plus_long, plus_court, duree, four, poele, casserole, annulee, au_plus_trois }
}

/// T11.26 — `schéma:recette`, un schéma que le code ne connaît pas, écrit par l'API seule : takalaya fait respecter chacune de ses
/// règles (refus testés, aucun id alloué par un refus), lit sa négation, son hyperonyme et sa comparaison par ses offices (la nuit,
/// `fill`, `compare`), sans prose dans la base.
#[test]
fn t11_26_an_unknown_corpus_written_by_the_api_only() {
    let mut r = recette_schema(Takalaya::new("fr", FAMILIES));
    let t = &mut r.t;
    assert_eq!(t.prose_ids(), None);                                                    // aucune prose dans cette base (D84)
    assert_eq!(t.vocabulary_id("polarité"), None);
    let livre = t.intern("livre").unwrap();
    let crepes = t.create_calque(None, r.recette, "crêpes").unwrap();
    assert_eq!(t.calque_schema(crepes), Some(r.schema));
    // contient : une étape dans une recette, une étape dans une étape ; un ingrédient de trop ; ce qui manque à une recette vide
    let preparer = t.create_calque(Some(crepes), r.etape, "préparer").unwrap();
    let melanger_c = t.create_calque(Some(preparer), r.etape, "mélanger").unwrap();
    let (farine, lait) = (t.intern_in_calque(crepes, "farine", Some(r.ingredient)).unwrap(), t.intern_in_calque(crepes, "lait", Some(r.ingredient)).unwrap());
    let before = t.allocated();
    assert_eq!(t.intern_in_calque(crepes, "oeufs", Some(r.ingredient)),
        Err(TakalayaError::Schema(SchemaError::TooManyMembers { calque: crepes, member_type: r.ingredient, at_most: 2 })));
    assert_eq!(t.create_calque(Some(preparer), r.recette, "recette dans une étape"),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: r.etape, member_type: r.recette })));
    assert_eq!(t.allocated(), before);
    assert!(t.missing_members(crepes).is_empty());
    let vide = t.create_calque(None, r.recette, "vide").unwrap();
    assert_eq!(t.missing_members(vide), vec![(r.etape, 1, 0)]);
    // l'acceptation et ses bornes : une étape demande une action ; la cuisson est fermée ; l'ingrédient utilisé vise un ingrédient
    let (melanger, cuire) = (t.intern("mélanger").unwrap(), t.intern("cuire").unwrap());
    let (step, _) = t.compound_in(melanger_c, r.etape, &[(r.action, melanger), (r.ingredient_utilise, farine), (r.cuisson, r.four)], 1).unwrap();
    assert_eq!(t.calque_parent(step), Some(melanger_c));
    let before = t.allocated();
    assert_eq!(t.compound_in(melanger_c, r.etape, &[(r.ingredient_utilise, lait)], 1),
        schema_error(SchemaError::TooFew { head_type: r.etape, role: r.action, at_least: 1, found: 0 }));
    assert_eq!(t.compound_in(melanger_c, r.etape, &[(r.action, melanger), (r.cuisson, r.casserole)], 1),
        schema_error(SchemaError::ValueNotAllowed { role: r.cuisson, value: r.casserole }));
    assert_eq!(t.compound_in(melanger_c, r.etape, &[(r.action, melanger), (r.ingredient_utilise, melanger)], 1),
        schema_error(SchemaError::WrongTarget { role: r.ingredient_utilise, target: melanger }));
    assert_eq!(t.compound_in(melanger_c, r.etape, &[(r.action, melanger), (r.temps_de_cuisson, livre)], 1),
        schema_error(SchemaError::RoleNotAccepted { head_type: r.etape, role: r.temps_de_cuisson }));
    assert_eq!(t.compound_in(crepes, r.recette, &[(r.cuisson, r.four)], 1),
        schema_error(SchemaError::RoleOfAnotherType { role: r.cuisson, owner_type: r.etape, head_type: r.recette }));
    assert_eq!(t.allocated(), before);
    // au plus 3 temps de cuisson
    let minutes: Vec<NodeId> = ["5", "10", "15", "20"].iter().map(|m| t.number(m).unwrap()).collect();
    let before = t.allocated();
    let times = |count: usize| -> Vec<(NodeId, NodeId)> { minutes[..count].iter().map(|&m| (r.temps_de_cuisson, m)).collect() };
    assert_eq!(t.compound_in(crepes, r.recette, &times(4), 1),
        schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most: 3, found: 4 }));
    assert_eq!(t.allocated(), before);
    t.compound_in(crepes, r.recette, &times(3), 1).unwrap();
    // la négation de la recette : un office, pas un id de la prose (D83)
    let (cancelled, _) = t.compound_in(preparer, r.etape, &[(r.action, cuire), (r.statut, r.annulee)], 3).unwrap();
    assert!(t.is_negated(cancelled) && !t.is_negated(step));
    assert_eq!(t.offices(OFFICE_NEGATION).into_iter().map(|(_, role, value)| (role, value)).collect::<Vec<_>>(), vec![(r.statut, Some(r.annulee))]);
    let question = Skeleton::canonical(&t.memory().layout(), r.etape, &[(r.action, cuire)]);
    let answer = fill(t.memory(), &question, &Cursors { width: 4, max_depth: 2, threshold: 0.0 });
    assert_eq!((answer.verdict, answer.no), (Verdict::No, 3.0));                          // l'étape « cuire » est annulée : « non »
    // l'hyperonyme et la nuit : les farines lèvent, la farine de riz non — une exception, sans prose
    let farine_generique = t.intern("farine").unwrap();
    let lever = t.intern("lever").unwrap();
    for name in ["farine de blé", "farine d'épeautre", "farine complète", "farine de seigle", "farine de riz"] {
        let flour = t.intern(name).unwrap();
        t.accumulate(flour, r.sorte_de, farine_generique, 40).unwrap();
    }
    for name in ["farine de blé", "farine d'épeautre", "farine complète", "farine de seigle"] {
        let flour = t.id(name).unwrap();
        t.compound(lever, &[(r.ingredient_utilise, flour)], 3).unwrap();
    }
    let rice = t.id("farine de riz").unwrap();
    t.compound(lever, &[(r.ingredient_utilise, rice), (r.statut, r.annulee)], 5).unwrap();
    let report = t.night();
    assert!(report.schemas >= 1 && report.exceptions >= 1, "{report:?}");
    let exceptions: Vec<String> = t.derived(rice, EXCEPTION).into_iter().map(|(schema, _)| t.render(schema)).collect();
    assert_eq!(exceptions, vec!["lever{ingrédient_utilisé: farine}".to_string()]);
    // la comparaison de la recette : ses trois offices
    let (pate_levee, crepe) = (t.intern("pâte levée").unwrap(), t.intern("crêpe").unwrap());
    let comparer = t.intern("comparer").unwrap();
    t.compound(comparer, &[(r.plus_long, pate_levee), (r.plus_court, crepe), (r.duree, r.temps_de_cuisson)], 1).unwrap();
    assert_eq!(compare(t.memory(), pate_levee, crepe, r.temps_de_cuisson, 2), Ordering3::Greater);
    assert_eq!(compare(t.memory(), crepe, pate_levee, r.temps_de_cuisson, 2), Ordering3::Less);
    assert_eq!(compare(t.memory(), crepe, pate_levee, r.action, 2), Ordering3::Unknown);   // un autre axe
    let _ = livre;
}

// ═══════════════════════════════ T11.27 — les cas de figure ═══════════════════════════════

/// Un schéma de code pour les cas de figure : fonction, méthode (hérite de fonction), lambda (hérite de fonction), appelable, classe,
/// fichier ; des rôles généraux et un rôle propre aux fonctions.
struct Code {
    t: Takalaya,
    schema: NodeId,
    fichier: NodeId,
    fonction: NodeId,
    methode: NodeId,
    lambda: NodeId,
    appelable: NodeId,
    classe: NodeId,
    decorateur: NodeId,
    corps: NodeId,
    soi: NodeId,
    appele: NodeId,
    retour: NodeId,
    argument: NodeId,
    asynchrone: NodeId,
    vrai: NodeId,
}

fn code_schema() -> Code {
    let mut t = Takalaya::new("en", FAMILIES);
    let schema = t.declare_schema("schéma:code").unwrap();
    let types: Vec<NodeId> = ["fichier", "fonction", "méthode", "lambda", "appelable", "classe"].iter().map(|n| t.declare_type(schema, n).unwrap()).collect();
    let (fichier, fonction, methode, lambda, appelable, classe) = (types[0], types[1], types[2], types[3], types[4], types[5]);
    let roles: Vec<NodeId> = ["décorateur", "corps", "soi", "appelé", "retour", "argument"].iter().map(|n| t.declare_role(schema, n).unwrap()).collect();
    let (decorateur, corps, soi, appele, retour, argument) = (roles[0], roles[1], roles[2], roles[3], roles[4], roles[5]);
    let asynchrone = t.declare_role(fonction, "asynchrone").unwrap();
    let (vrai, faux) = (t.declare_value(asynchrone, "vrai").unwrap(), t.declare_value(asynchrone, "faux").unwrap());
    t.add_rule(asynchrone, PARMI, vrai).unwrap();
    t.add_rule(asynchrone, PARMI, faux).unwrap();
    t.inherit(methode, fonction).unwrap();
    t.inherit(lambda, fonction).unwrap();
    t.add_rule(fichier, CONTIENT, fonction).unwrap();
    t.add_rule(fichier, CONTIENT, classe).unwrap();
    for accepted in [decorateur, corps, asynchrone, appele, retour] {
        t.add_rule(fonction, ACCEPTE, accepted).unwrap();
    }
    t.add_rule(methode, ACCEPTE, soi).unwrap();
    t.write_rule(lambda, &RuleSpec::new(ACCEPTE).target(decorateur).at_most(0)).unwrap();   // une lambda n'a pas de décorateur
    t.write_rule(appelable, &RuleSpec::new(ACCEPTE).target(decorateur).at_most(2)).unwrap();
    t.add_rule(appele, VERS, fonction).unwrap();
    t.write_rule(retour, &RuleSpec::new(ACCEPTE).at_most(1)).unwrap();                      // la borne du rôle, partout (D82)
    t.write_rule(argument, &RuleSpec::new(ORDONNE)).unwrap();                               // l'ordre du rôle, partout
    Code { t, schema, fichier, fonction, methode, lambda, appelable, classe, decorateur, corps, soi, appele, retour, argument, asynchrone, vrai }
}

/// T11.27 — les cas de figure, un par un : l'héritage (méthode reçoit les règles de fonction plus les siennes ; lambda masque une
/// règle par une borne 0 ; le plus proche gagne, ordre fixé par id ; un cycle refusé), un membre ou une cible d'un sous-type, un rôle
/// propre à un type et ses valeurs fermées, la borne et l'ordre portés par un rôle, la portée héritée.
#[test]
fn t11_27_cases_inheritance_roles_bounds_scope() {
    let mut c = code_schema();
    let t = &mut c.t;
    let projet_type = t.intern("projet").unwrap();
    let projet = t.create_calque(None, projet_type, "p").unwrap();
    let main = t.create_calque(Some(projet), c.fichier, "main.py").unwrap();
    let f = t.create_calque(Some(main), c.fonction, "f").unwrap();
    // un membre d'un sous-type vaut pour son parent : une méthode dans un fichier (fichier contient fonction)
    let m = t.create_calque(Some(main), c.methode, "m").unwrap();
    let x = t.intern_in_calque(f, "x", None).unwrap();
    // l'héritage : méthode accepte ce qu'accepte fonction, plus `soi` ; fonction n'accepte pas `soi`
    t.compound_in(f, c.methode, &[(c.decorateur, x), (c.soi, x), (c.corps, x)], 1).unwrap();
    assert_eq!(t.compound_in(f, c.fonction, &[(c.soi, x)], 1), schema_error(SchemaError::RoleNotAccepted { head_type: c.fonction, role: c.soi }));
    // lambda masque `décorateur` par une borne 0 : le plus proche gagne (D81)
    assert_eq!(t.compound_in(f, c.lambda, &[(c.decorateur, x)], 1),
        schema_error(SchemaError::TooMany { head_type: c.lambda, role: c.decorateur, at_most: 0, found: 1 }));
    t.compound_in(f, c.lambda, &[(c.corps, x)], 1).unwrap();
    assert_eq!(t.resolved_rules(c.lambda).acceptance(c.decorateur).and_then(|bounds| bounds.at_most), Some(0));
    // deux parents : fonction (plus petit id) avant appelable ; la borne 2 d'appelable ne vaut pas pour méthode
    t.inherit(c.methode, c.appelable).unwrap();
    assert_eq!(t.resolved_rules(c.methode).ancestors, vec![c.methode, c.fonction, c.appelable]);
    t.compound_in(f, c.methode, &[(c.decorateur, x), (c.decorateur, m), (c.decorateur, f)], 1).unwrap();
    let effective: Vec<(NodeId, NodeId, Option<NodeId>)> = t.effective_rules(c.methode).iter().map(|rule| (rule.anchor, rule.spec.sort, rule.spec.target)).collect();
    assert_eq!(effective.first(), Some(&(c.methode, ACCEPTE, Some(c.soi))));                    // ses règles d'abord
    assert!(!effective.contains(&(c.appelable, ACCEPTE, Some(c.decorateur))));                 // la clé est déjà prise par fonction
    // un cycle, une nature différente : refusés
    assert_eq!(t.inherit(c.fonction, c.methode), Err(TakalayaError::Cycle(c.fonction)));
    assert_eq!(t.inherit(c.methode, c.corps), Err(TakalayaError::NotASchemaEntry(c.corps)));
    // une cible d'un sous-type : `appelé →vers→ fonction` laisse viser une méthode
    t.compound_in(f, c.fonction, &[(c.appele, m)], 1).unwrap();
    assert_eq!(t.compound_in(f, c.fonction, &[(c.appele, x)], 1), schema_error(SchemaError::WrongTarget { role: c.appele, target: x }));
    // un rôle propre à un type (D80) : asynchrone vit dans `fonction`, se résout dans sa portée, vaut pour méthode, pas pour classe
    assert_eq!(t.calque_path(c.asynchrone), vec![c.asynchrone, c.fonction, c.schema]);
    assert_eq!(t.resolve_name_in("vocabulaire", "vrai", c.asynchrone), Ok(Some(c.vrai)));
    t.compound_in(f, c.fonction, &[(c.asynchrone, c.vrai)], 1).unwrap();
    t.compound_in(f, c.methode, &[(c.asynchrone, c.vrai)], 1).unwrap();
    let k = t.create_calque(Some(main), c.classe, "K").unwrap();
    assert_eq!(t.compound_in(k, c.classe, &[(c.asynchrone, c.vrai)], 1),
        schema_error(SchemaError::RoleOfAnotherType { role: c.asynchrone, owner_type: c.fonction, head_type: c.classe }));
    let peut_etre = t.intern("peut-être").unwrap();
    assert_eq!(t.compound_in(f, c.fonction, &[(c.asynchrone, peut_etre)], 1),
        schema_error(SchemaError::ValueNotAllowed { role: c.asynchrone, value: peut_etre }));
    assert_eq!(t.accumulate(f, c.asynchrone, peut_etre, 1), Err(TakalayaError::Schema(SchemaError::ValueNotAllowed { role: c.asynchrone, value: peut_etre })));
    // la borne portée par un rôle (partout) et sa combinaison avec celle du type : la plus stricte
    assert_eq!(t.compound_in(f, c.fonction, &[(c.retour, x), (c.retour, m)], 1),
        schema_error(SchemaError::TooMany { head_type: c.fonction, role: c.retour, at_most: 1, found: 2 }));
    let three = t.write_rule(c.fonction, &RuleSpec::new(ACCEPTE).target(c.retour).at_most(3)).unwrap();
    assert_eq!(t.compound_in(f, c.fonction, &[(c.retour, x), (c.retour, m)], 1),
        schema_error(SchemaError::TooMany { head_type: c.fonction, role: c.retour, at_most: 1, found: 2 }));
    let _ = three;
    // l'ordre porté par un rôle : `argument` sans rang est refusé, avec un rang il passe (la tête ne l'accepte pas : un fichier libre)
    let libre_type = t.intern("libre").unwrap();
    let libre = t.create_calque(None, libre_type, "brouillon").unwrap();
    let appel = t.declare_type(c.schema, "appel").unwrap();
    let appels = t.create_calque(Some(main), c.fonction, "appels").unwrap();
    let argument_1 = t.ranked_role(c.argument, 1).unwrap();
    t.compound_in(appels, appel, &[(argument_1, x)], 1).unwrap();
    assert_eq!(t.compound_in(appels, appel, &[(c.argument, x)], 1), schema_error(SchemaError::RankRequired { head_type: appel, role: c.argument }));
    t.compound_in(libre, appel, &[(c.argument, x)], 1).unwrap();                               // un calque sans schéma ne vérifie rien
    // la portée héritée : `module` hérite de `fichier`, qui s'arrête aux natifs (puis) ; la règle de `fichier` vaut pour `module`
    let natifs_type = t.declare_type(c.schema, "natifs").unwrap();
    let natifs = t.create_calque(Some(c.schema), natifs_type, "natifs").unwrap();
    let len = t.intern_in_calque(natifs, "len", None).unwrap();
    t.add_rule(c.fichier, PUIS, natifs).unwrap();
    let module = t.declare_type(c.schema, "module").unwrap();
    t.inherit(module, c.fichier).unwrap();
    let mo = t.create_calque(Some(projet), module, "mo.py").unwrap();
    let mot = t.intern("mot").unwrap();
    let _ = mot;
    assert_eq!(t.resolve_name("len", mo), Some(len));
    assert_eq!(t.resolve_name("mot", mo), None);                                               // la base n'est pas regardée après les natifs
    assert_eq!(t.resolve_name("mot", projet), Some(mot));
}

/// T11.27b — les règles modifiées dans une version (D85) : écrire, retirer, modifier dans la version ; la base ne voit rien ;
/// `rewind_version` oublie ; `fold_into` verse ; deux versions, deux piles.
#[test]
fn t11_27b_rules_changed_in_a_version() {
    let mut r = recette_schema(Takalaya::new("fr", FAMILIES));
    let t = &mut r.t;
    let crepes = t.create_calque(None, r.recette, "crêpes").unwrap();
    let minutes: Vec<NodeId> = ["5", "10", "15", "20"].iter().map(|m| t.number(m).unwrap()).collect();
    let four_times: Vec<(NodeId, NodeId)> = minutes.iter().map(|&m| (r.temps_de_cuisson, m)).collect();
    let v = t.open_version(None).unwrap();
    let w = t.open_version(None).unwrap();
    let au_plus_quatre = t.version_modify_rule(v, r.au_plus_trois, None, Some(4)).unwrap();
    assert_ne!(au_plus_quatre, r.au_plus_trois);
    assert!(t.version_rules_of(v, r.recette).unwrap().contains(&au_plus_quatre));
    assert!(!t.version_rules_of(v, r.recette).unwrap().contains(&r.au_plus_trois));
    t.version_compound_in(v, crepes, r.recette, &four_times, 1).unwrap();                      // la version : 4 temps passent
    assert_eq!(t.version_compound_in(w, crepes, r.recette, &four_times, 1),                    // l'autre version : 3 au plus
        schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most: 3, found: 4 }));
    assert_eq!(t.compound_in(crepes, r.recette, &four_times, 1),                               // la base : 3 au plus
        schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most: 3, found: 4 }));
    assert!(t.rules_of(r.recette).contains(&r.au_plus_trois) && !t.rules_of(r.recette).contains(&au_plus_quatre));
    // une règle écrite dans la version : une recette contient des notes, dans la version seulement
    let note = t.declare_type(r.schema, "note").unwrap();
    let contient_note = t.version_write_rule(v, r.recette, &RuleSpec::new(CONTIENT).target(note)).unwrap();
    assert!(t.version_rules_of(v, r.recette).unwrap().contains(&contient_note));
    assert_eq!(t.create_calque(Some(crepes), note, "n1").map(|_| ()),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: r.recette, member_type: note })));
    // une règle retirée dans la version : le statut redevient ouvert dans la version, pas dans la base
    let statut_rule = t.rules_of(r.statut).into_iter().find(|&rule| t.rule(rule).unwrap().spec.sort == PARMI).unwrap();
    t.version_retire_rule(v, statut_rule).unwrap();
    // (D114 : le lien `statut` se pose sur une étape, qui accepte `statut` ; sur la recette, qui ne l'accepte pas, il est refusé)
    let peut_etre = t.intern("peut-être").unwrap();
    let melanger = t.create_calque(Some(crepes), r.etape, "mélanger").unwrap();
    assert_eq!(t.version_accumulate(v, crepes, r.statut, peut_etre, 1), Err(TakalayaError::Schema(SchemaError::RoleNotAccepted { head_type: r.recette, role: r.statut })));
    t.version_accumulate(v, melanger, r.statut, peut_etre, 1).unwrap();
    assert_eq!(t.accumulate(melanger, r.statut, peut_etre, 1), Err(TakalayaError::Schema(SchemaError::ValueNotAllowed { role: r.statut, value: peut_etre })));
    // rewind : la version revoit la base
    t.rewind_version(v).unwrap();
    assert!(t.version_rules_of(v, r.recette).unwrap().contains(&r.au_plus_trois));
    assert!(t.version_compound_in(v, crepes, r.recette, &four_times, 1).is_err());
    // fold_into : la base reçoit la règle modifiée
    let au_plus_quatre = t.version_modify_rule(v, r.au_plus_trois, None, Some(4)).unwrap();
    t.fold_into(v).unwrap();
    assert!(t.rules_of(r.recette).contains(&au_plus_quatre) && !t.rules_of(r.recette).contains(&r.au_plus_trois));
    t.compound_in(crepes, r.recette, &four_times, 1).unwrap();
    assert_eq!(t.rule(r.au_plus_trois).unwrap().count, 0);                                     // l'ancienne reste connue, retirée
    // la base a changé : le cache des règles résolues aussi (D86) — modifier dans la base, la vérification suit
    let au_plus_deux = t.modify_rule(au_plus_quatre, None, Some(2)).unwrap();
    assert_eq!(t.compound_in(crepes, r.recette, &four_times[..3], 1),
        schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most: 2, found: 3 }));
    assert_eq!(t.rule(au_plus_deux).unwrap().spec.at_most, Some(2));
}

/// T11.43 — le résolveur d'une version (D117) : tant que la version n'a écrit ni règle ni fait de nature depuis un nœud de la base, ses
/// vérifications lisent le cache des règles de la base ; dès qu'elle en écrit, elles relisent à travers elle — dans la même version,
/// au milieu de ses écritures. Une base modifiée pendant que la version est ouverte : la version suit.
#[test]
fn t11_43_the_resolver_of_a_version() {
    let mut r = recette_schema(Takalaya::new("fr", FAMILIES));
    let t = &mut r.t;
    let crepes = t.create_calque(None, r.recette, "crêpes").unwrap();
    let minutes: Vec<NodeId> = ["5", "10", "15", "20"].iter().map(|m| t.number(m).unwrap()).collect();
    let four_times: Vec<(NodeId, NodeId)> = minutes.iter().map(|&m| (r.temps_de_cuisson, m)).collect();
    let too_many = |at_most| schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most, found: 4 });
    // 1. une version sans règle : le cache de la base (rempli par la base) sert ; 3 temps passent, 4 non
    t.compound_in(crepes, r.recette, &four_times[..3], 1).unwrap();
    let v = t.open_version(None).unwrap();
    t.version_occurrence_in(v, crepes, r.recette, &four_times[..3]).unwrap();
    let calque_neuf = t.version_create_calque(v, crepes, r.etape, "étape neuve").unwrap();    // un calque neuf ne lève rien
    t.version_accumulate(v, calque_neuf, r.statut, r.annulee, 1).unwrap();                    // un lien compté non plus
    assert_eq!(t.version_compound_in(v, crepes, r.recette, &four_times, 1), too_many(3));
    // 2. la même version modifie la règle : la vérification suivante lit la règle de la version
    t.version_modify_rule(v, r.au_plus_trois, None, Some(4)).unwrap();
    t.version_compound_in(v, crepes, r.recette, &four_times, 1).unwrap();
    assert_eq!(t.compound_in(crepes, r.recette, &four_times, 1), too_many(3));               // la base : toujours 3
    // 3. un héritage écrit dans une version (un fait de nature depuis un nœud de la base) : `menu →est→ recette`, vu par la version
    let menu = t.declare_type(r.schema, "menu").unwrap();
    let midi = t.create_calque(None, menu, "midi").unwrap();
    let w = t.open_version(None).unwrap();
    t.version_compound_in(w, midi, menu, &four_times, 1).unwrap();                             // menu n'a pas de borne
    t.version_fact(w, menu, EST, r.recette).unwrap();
    assert_eq!(t.version_compound_in(w, midi, menu, &four_times, 1),
        schema_error(SchemaError::TooMany { head_type: menu, role: r.temps_de_cuisson, at_most: 3, found: 4 }));
    t.compound_in(midi, menu, &four_times, 1).unwrap();                                        // la base : menu n'hérite de rien
    // 4. la base change pendant qu'une version sans règle est ouverte : la version suit (le cache de la base est vidé)
    let x = t.open_version(None).unwrap();
    t.version_compound_in(x, crepes, r.recette, &four_times[..3], 1).unwrap();
    let au_plus_deux = t.modify_rule(r.au_plus_trois, None, Some(2)).unwrap();
    assert_eq!(t.version_compound_in(x, crepes, r.recette, &four_times[..3], 1),
        schema_error(SchemaError::TooMany { head_type: r.recette, role: r.temps_de_cuisson, at_most: 2, found: 3 }));
    assert_eq!(t.rule(au_plus_deux).unwrap().spec.at_most, Some(2));
}

/// T11.27c — deux schémas dans une même base (le code, la recette, la prose) : chacun ses noms, ses règles, ses offices ; un rôle de
/// l'un refusé dans un calque de l'autre ; les deux négations coexistent. Un calque qui change de type change de schéma.
#[test]
fn t11_27c_two_schemas_and_a_calque_that_changes_schema() {
    let c = code_schema();
    let mut r = recette_schema(c.t);
    let t = &mut r.t;
    let p = t.prose().unwrap();
    // les noms : `durée` de la recette et un `durée` du code sont deux nœuds
    let code_duree = t.declare_role(c.schema, "durée").unwrap();
    assert_ne!(code_duree, r.duree);
    assert_eq!(t.resolve_name_in("vocabulaire", "durée", c.schema), Ok(Some(code_duree)));
    assert_eq!(t.resolve_name_in("vocabulaire", "durée", r.schema), Ok(Some(r.duree)));
    // un rôle d'un schéma dans un calque de l'autre : refusé
    let projet_type = t.intern("projet").unwrap();
    let projet = t.create_calque(None, projet_type, "p").unwrap();
    let main = t.create_calque(Some(projet), c.fichier, "main.py").unwrap();
    let f = t.create_calque(Some(main), c.fonction, "f").unwrap();
    let crepes = t.create_calque(None, r.recette, "crêpes").unwrap();
    let melanger = t.intern("mélanger").unwrap();
    assert_eq!(t.compound_in(f, c.fonction, &[(r.action, melanger)], 1),
        schema_error(SchemaError::RoleNotAllowed { calque: f, role: r.action, calque_type: c.fonction }));
    assert_eq!(t.compound_in(crepes, r.recette, &[(c.corps, melanger)], 1),
        schema_error(SchemaError::RoleNotAllowed { calque: crepes, role: c.corps, calque_type: r.recette }));
    // les deux négations : la prose et la recette
    let mut pairs: Vec<(NodeId, Option<NodeId>)> = t.offices(OFFICE_NEGATION).into_iter().map(|(_, role, value)| (role, value)).collect();
    let mut expected = vec![(r.statut, Some(r.annulee)), (p.polarite, Some(p.non))];
    pairs.sort_unstable();
    expected.sort_unstable();
    assert_eq!(pairs, expected);
    let (voler, pingouin) = (t.intern("voler").unwrap(), t.intern("pingouin").unwrap());
    let agent = t.role("agent").unwrap();
    let no_fly = t.event(voler, &[(agent, pingouin), (p.polarite, p.non)]).unwrap();
    let preparer = t.create_calque(Some(crepes), r.etape, "préparer").unwrap();
    let (cancelled, _) = t.compound_in(preparer, r.etape, &[(r.action, melanger), (r.statut, r.annulee)], 1).unwrap();
    assert!(t.is_negated(no_fly) && t.is_negated(cancelled));
    // un calque qui change de type, donc de schéma : g, une fonction, devient une étape
    let g = t.create_calque(Some(crepes), r.etape, "g").unwrap();
    t.compound_in(g, r.etape, &[(r.action, melanger)], 1).unwrap();
    let h = t.create_calque(Some(main), c.fonction, "h").unwrap();
    assert_eq!(t.calque_schema(h), Some(c.schema));
    assert_eq!(t.set_calque_type(h, r.etape),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: c.fichier, member_type: r.etape })));   // le fichier ne contient pas d'étape
    let libre_type = t.intern("libre").unwrap();
    let libre = t.create_calque(None, libre_type, "libre").unwrap();
    let k = t.create_calque(Some(libre), c.fonction, "k").unwrap();
    t.compound_in(k, c.fonction, &[(c.corps, melanger)], 1).unwrap();
    t.set_calque_type(k, r.etape).unwrap();
    assert_eq!((t.calque_type(k), t.calque_schema(k)), (Some(r.etape), Some(r.schema)));
    t.compound_in(k, r.etape, &[(r.action, melanger)], 1).unwrap();
    assert_eq!(t.compound_in(k, c.fonction, &[(c.corps, melanger)], 1),
        schema_error(SchemaError::RoleNotAllowed { calque: k, role: c.corps, calque_type: r.etape }));
}

// ═══════════════════════════════ T11.28 — le déterminisme ═══════════════════════════════

/// recette_base — Une base complète de recette (schéma, calques, composés, une nuit), construite deux fois pour T11.28.
fn recette_base() -> Takalaya {
    let mut r = recette_schema(Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 }));
    let t = &mut r.t;
    let crepes = t.create_calque(None, r.recette, "crêpes").unwrap();
    let preparer = t.create_calque(Some(crepes), r.etape, "préparer").unwrap();
    let farine = t.intern_in_calque(crepes, "farine", Some(r.ingredient)).unwrap();
    let melanger = t.intern("mélanger").unwrap();
    for i in 0..20 {
        let action = t.intern(&format!("geste{}", i % 7)).unwrap();
        t.compound_in(preparer, r.etape, &[(r.action, action), (r.ingredient_utilise, farine), (r.cuisson, if i % 2 == 0 { r.four } else { r.poele })], 1).unwrap();
    }
    t.compound_in(preparer, r.etape, &[(r.action, melanger), (r.statut, r.annulee)], 2).unwrap();
    t.night();
    r.t
}

/// T11.28 — mêmes opérations → même fichier, octet pour octet (deux constructions) ; la copie déterministe (étape 9) rend une base dont
/// la copie est identique et qui fait respecter les mêmes règles.
#[test]
fn t11_28_determinism() {
    let dir = std::env::temp_dir().join(format!("takalaya_t11_28_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (first, second) = (recette_base(), recette_base());
    first.save(&dir.join("a.rkyv")).unwrap();
    second.save(&dir.join("b.rkyv")).unwrap();
    assert_eq!(std::fs::read(dir.join("a.rkyv")).unwrap(), std::fs::read(dir.join("b.rkyv")).unwrap());
    first.export_snapshot(&dir.join("a.snap")).unwrap();
    second.export_snapshot(&dir.join("b.snap")).unwrap();
    assert_eq!(std::fs::read(dir.join("a.snap")).unwrap(), std::fs::read(dir.join("b.snap")).unwrap());
    let mut copy = Takalaya::import_snapshot(&dir.join("a.snap")).unwrap();
    copy.export_snapshot(&dir.join("copy.snap")).unwrap();
    // la copie recrée ses ids (étape 9 : « avec d'autres ids ») ; la copie de la copie est la copie, octet pour octet
    let copy_of_copy = Takalaya::import_snapshot(&dir.join("copy.snap")).unwrap();
    copy_of_copy.export_snapshot(&dir.join("copy2.snap")).unwrap();
    assert_eq!(std::fs::read(dir.join("copy.snap")).unwrap(), std::fs::read(dir.join("copy2.snap")).unwrap());
    let rule_texts = |t: &Takalaya| -> Vec<String> {
        let mut texts: Vec<String> = (1..t.allocated()).filter(|&id| t.rule(id).is_some()).map(|id| format!("{} ×{:?}", t.render(id), t.compound_count(id))).collect();
        texts.sort();
        texts
    };
    assert_eq!(rule_texts(&copy), rule_texts(&first));                                        // les mêmes règles, par leurs noms
    assert_eq!(rule_texts(&first).len(), 17);                                               // les 17 règles de `schéma:recette`
    // la copie fait respecter les règles : la cuisson fermée, la borne des ingrédients
    let schema = copy.vocabulary_id("schéma:recette").unwrap();
    let (etape, ingredient, action) = (copy.schema_type(schema, "étape").unwrap(), copy.schema_type(schema, "ingrédient").unwrap(), copy.schema_role(schema, "action").unwrap());
    let cuisson = copy.schema_role(etape, "cuisson").unwrap();
    let casserole = copy.schema_entry(cuisson, "casserole", NOTION).unwrap();
    let crepes = copy.id("crêpes").unwrap();
    let preparer = copy.resolve_name("préparer", crepes).unwrap();
    let geste = copy.id("geste1").unwrap();
    assert_eq!(copy.compound_in(preparer, etape, &[(action, geste), (cuisson, casserole)], 1),
        schema_error(SchemaError::ValueNotAllowed { role: cuisson, value: casserole }));
    copy.intern_in_calque(crepes, "lait", Some(ingredient)).unwrap();
    assert!(matches!(copy.intern_in_calque(crepes, "oeufs", Some(ingredient)), Err(TakalayaError::Schema(SchemaError::TooManyMembers { .. }))));
    let first_etape = first.schema_type(first.vocabulary_id("schéma:recette").unwrap(), "étape").unwrap();
    assert_eq!((copy.rules_of(etape).len(), first.rules_of(first_etape).len()), (5, 5));      // contient étape, accepte action, cuisson, ingrédient_utilisé, statut
    std::fs::remove_dir_all(&dir).ok();
}

// ═══════════════════════════════ T11.29 — la prose rejouée ═══════════════════════════════

/// Le scénario de T11.29 : une petite ingestion de prose (polarité, temps, modalité, groupe, quantités, comparaison, is_a, ≈), la
/// nuit, puis `fill` et `compare` ; tout est rendu PAR LES NOMS et trié par texte, pour comparer deux bases dont les ids diffèrent
/// (avant et après D84). N'emploie que des fonctions qui existent avant et après D84 (les noms de la prose par `vocabulary_id`).
fn prose_scenario() -> String {
    let mut t = Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 });
    t.prose_schema().unwrap();
    let v = |t: &Takalaya, name: &str| t.vocabulary_id(name).unwrap_or_else(|| panic!("{name}"));
    let (pol, non, is_a, sup, inf, axe) = (v(&t, "polarité"), v(&t, "non"), v(&t, "is_a"), v(&t, "supérieur"), v(&t, "inférieur"), v(&t, "axe"));
    let (temps, passe, modalite, possible, attribut, gt, similar) =
        (v(&t, "temps"), v(&t, "passé"), v(&t, "modalité"), v(&t, "possible"), v(&t, "attribut"), v(&t, ">"), v(&t, "≈"));
    let (agent, patient) = (t.role("agent").unwrap(), t.role("patient").unwrap());
    let w = |t: &mut Takalaya, word: &str| t.intern(word).unwrap();
    let mut lines: Vec<String> = Vec::new();
    // 1. les oiseaux volent, le pingouin non (T8.16) ; is_a vers oiseau
    let (oiseau, voler, pingouin) = (w(&mut t, "oiseau"), w(&mut t, "voler"), w(&mut t, "pingouin"));
    for bird in ["moineau", "merle", "aigle", "mésange", "pingouin"] {
        let bird = w(&mut t, bird);
        t.accumulate(bird, is_a, oiseau, 40).unwrap();
    }
    for bird in ["moineau", "merle", "aigle", "mésange"] {
        let bird = w(&mut t, bird);
        for _ in 0..3 { t.event(voler, &[(agent, bird)]).unwrap(); }
    }
    let mut negated = 0;
    for _ in 0..5 { negated = t.event(voler, &[(agent, pingouin), (pol, non)]).unwrap(); }
    let moineau = w(&mut t, "moineau");
    let past = t.event(voler, &[(agent, moineau), (temps, passe)]).unwrap();
    let nager = w(&mut t, "nager");
    let maybe = t.event(nager, &[(agent, pingouin), (modalite, possible)]).unwrap();
    // 2. un groupe qualifié, une chasse
    let (chat, noir, chasser, souris) = (w(&mut t, "chat"), w(&mut t, "noir"), w(&mut t, "chasser"), w(&mut t, "souris"));
    let group = t.group(chat, &[(attribut, noir)]).unwrap();
    let hunt = t.event(chasser, &[(agent, group), (patient, souris)]).unwrap();
    // 3. les quantités
    let (kg, lynx) = (w(&mut t, "kg"), w(&mut t, "lynx"));
    let poids = t.role("poids").unwrap();
    let (n20, n5, n3) = (t.number("20").unwrap(), t.number("5").unwrap(), t.number("3").unwrap());
    let (q20, q5, q3) = (t.quantity(kg, n20, None).unwrap(), t.quantity(kg, n5, None).unwrap(), t.quantity(kg, n3, Some(gt)).unwrap());
    t.accumulate(lynx, poids, q20, 1).unwrap();
    t.accumulate(chat, poids, q5, 2).unwrap();
    t.accumulate(chat, poids, q3, 1).unwrap();
    // 4. une comparaison lue, héritée par is_a et ≈
    let (comparer, fusil, couteau, griffe, lame) = (w(&mut t, "comparer"), w(&mut t, "fusil"), w(&mut t, "couteau"), w(&mut t, "griffe"), w(&mut t, "lame"));
    let letalite = t.role("létalité").unwrap();
    t.compound(comparer, &[(sup, fusil), (inf, couteau), (axe, letalite)], 1).unwrap();
    t.accumulate(griffe, is_a, lame, 30).unwrap();
    t.link_derived(lame, similar, couteau, 0.9).unwrap();
    // 5. la montée : renard et chat sont des carnivores, souris un rongeur
    let (renard, carnivore, rongeur, manger, mulot) = (w(&mut t, "renard"), w(&mut t, "carnivore"), w(&mut t, "rongeur"), w(&mut t, "manger"), w(&mut t, "mulot"));
    for c in [renard, chat] { t.accumulate(c, is_a, carnivore, 50).unwrap(); }
    for r in [souris, mulot] { t.accumulate(r, is_a, rongeur, 50).unwrap(); }
    for _ in 0..4 { t.event(manger, &[(agent, chat), (patient, souris)]).unwrap(); }
    for _ in 0..4 { t.event(manger, &[(agent, chat), (patient, mulot)]).unwrap(); }
    for _ in 0..3 { t.event(manger, &[(agent, renard), (patient, mulot)]).unwrap(); }
    // les lectures de la prose, avant la nuit
    let name = |t: &Takalaya, id: Option<NodeId>| id.map(|id| t.render(id)).unwrap_or_else(|| "rien".to_string());
    lines.push(format!("nié : {} {} {}", t.is_negated(negated), t.is_negated(past), t.is_negated(hunt)));
    lines.push(format!("temps : {} ; modalité : {} / {}", name(&t, t.tense(past)), name(&t, t.modality(maybe)), name(&t, t.modality(past))));
    let mut detours: Vec<String> = t.detours(group).into_iter().map(|(r, p)| format!("{}={}", t.render(r), t.render(p))).collect();
    detours.sort();
    lines.push(format!("détours du groupe : {detours:?}"));
    let is = |t: &Takalaya, id: NodeId, nature: &str| t.is(id, t.vocabulary_id(nature).unwrap());
    lines.push(format!("natures : {} {} {} {} {}", is(&t, past, "événement"), is(&t, group, "groupe"), is(&t, q20, "quantité"), is(&t, voler, "verbe"), is(&t, group, "événement")));
    let mut quantities: Vec<String> = t.quantities(chat, poids).into_iter().map(|(value, unit, cmp, count)| format!("{value} {} {} ×{count}", t.render(unit), name(&t, cmp))).collect();
    quantities.sort();
    lines.push(format!("quantités du chat : {quantities:?} ; moyenne : {:?}", t.mean_quantity(chat, poids).map(|(m, u)| (m, t.render(u)))));
    let memory = t.memory();
    lines.push(format!("compare : lynx/chat {:?}, fusil/griffe {:?}, griffe/fusil {:?}, lynx/fusil {:?}",
        compare(memory, lynx, chat, poids, 3), compare(memory, fusil, griffe, letalite, 3), compare(memory, griffe, fusil, letalite, 3), compare(memory, lynx, fusil, letalite, 3)));
    let cursors = Cursors { width: 8, max_depth: 3, threshold: 0.0 };
    let render_answer = |t: &Takalaya, question: &Skeleton| -> String {
        let answer = fill(t.memory(), question, &cursors);
        let mut paths: Vec<String> = answer.paths.iter().map(|path| {
            let edges: Vec<String> = path.edges.iter().map(|&(s, r, c)| format!("{} -{}-> {}", t.render(s), t.render(r), t.render(c))).collect();
            format!("{}:{:.3}:{}", if path.polarity { "oui" } else { "non" }, path.score, edges.join(" ; "))
        }).collect();
        paths.sort();
        format!("{:?} oui={:.3} non={:.3} {paths:?}", answer.verdict, answer.yes, answer.no)
    };
    let layout = t.memory().layout();
    let q_pingouin = Skeleton::canonical(&layout, voler, &[(agent, pingouin)]);
    let q_renard = Skeleton::canonical(&layout, manger, &[(agent, renard), (patient, souris)]);
    lines.push(format!("fill pingouin vole (avant la nuit) : {}", render_answer(&t, &q_pingouin)));
    lines.push(format!("fill renard mange souris (avant la nuit) : {}", render_answer(&t, &q_renard)));
    // la nuit
    let report = t.night();
    lines.push(format!("nuit : alias {} ≈ {} schémas {} exceptions {} motifs {} sous-arbres {}", report.aliases, report.similar_edges, report.schemas, report.exceptions, report.motifs, report.subtree_counts));
    let exception = t.vocabulary_id("exception").unwrap();
    let mut exceptions: Vec<String> = t.derived(pingouin, exception).into_iter().map(|(s, c)| format!("{} {c}", t.render(s))).collect();
    exceptions.sort();
    lines.push(format!("exceptions du pingouin : {exceptions:?}"));
    let mut compounds: Vec<String> = (1..t.allocated())
        .filter(|&id| t.is_compound(id) && t.head(id).and_then(|h| t.name(h)) != Some("règle"))
        .map(|id| format!("{} ×{} conf={:?}", t.render(id), t.compound_count(id).unwrap_or(0), t.confidence(id)))
        .collect();
    compounds.sort();
    lines.push(format!("composés : {compounds:?}"));
    let mut motifs: Vec<String> = t.motifs().into_iter().map(|(roles, head, conf)| {
        let roles: Vec<String> = roles.iter().map(|&r| t.render(r)).collect();
        format!("{}[{}]={conf:.3}", roles.join("+"), name(&t, head))
    }).collect();
    motifs.sort();
    lines.push(format!("motifs : {motifs:?}"));
    let mut similar_of_chat: Vec<String> = t.derived(chat, similar).into_iter().map(|(s, c)| format!("{} {c:.3}", t.render(s))).collect();
    similar_of_chat.sort();
    lines.push(format!("≈ du chat : {similar_of_chat:?}"));
    lines.push(format!("fill pingouin vole (après la nuit) : {}", render_answer(&t, &q_pingouin)));
    lines.push(format!("fill renard mange souris (après la nuit) : {}", render_answer(&t, &q_renard)));
    let mut profile: Vec<String> = t.links_typed(pingouin).into_iter().map(|(r, c, n)| format!("{} -{}-> {} {n}", t.render(pingouin), t.render(r), t.render(c))).collect();
    profile.sort();
    lines.push(format!("profil du pingouin : {profile:?}"));
    lines.join("\n")
}

/// La sortie du même scénario sur le binaire d'AVANT D84 (le commit 3197681, réservés 1 à 69, la prose en ids réservés), capturée le
/// 27 octobre 2026 dans un arbre de travail séparé (`git worktree`), par le même code.
const PROSE_SCENARIO_BEFORE_D84: &str = r#"nié : true false false
temps : passé ; modalité : possible / rien
détours du groupe : ["attribut=noir"]
natures : true true true true false
quantités du chat : ["3 kg > ×1", "5 kg rien ×2"] ; moyenne : Some((4.333333333333333, "kg"))
compare : lynx/chat Greater, fusil/griffe Greater, griffe/fusil Less, lynx/fusil Unknown
fill pingouin vole (avant la nuit) : Yes oui=12.957 non=5.000 ["non:5.000:voler{polarité: non, agent: pingouin} -polarité-> non", "oui:2.991:pingouin -≈-> aigle ; voler{agent: aigle} -kind-> voler", "oui:2.991:pingouin -≈-> merle ; voler{agent: merle} -kind-> voler", "oui:2.991:pingouin -≈-> mésange ; voler{agent: mésange} -kind-> voler", "oui:3.984:pingouin -≈-> moineau ; voler{agent: moineau} -kind-> voler"]
fill renard mange souris (avant la nuit) : Yes oui=6.975 non=-0.000 ["oui:2.991:souris -≈-> mulot ; manger{agent: renard, patient: mulot} -kind-> manger", "oui:3.984:renard -≈-> chat ; manger{agent: chat, patient: souris} -kind-> manger"]
nuit : alias 0 ≈ 31 schémas 2 exceptions 1 motifs 7 sous-arbres 0
exceptions du pingouin : ["voler{agent: oiseau} 0.005"]
composés : ["chasser{agent: chat{attribut: noir}, patient: souris} ×1 conf=None", "chat{attribut: noir} ×1 conf=None", "comparer{supérieur: fusil, inférieur: couteau, axe: létalité} ×1 conf=None", "kg{valeur: 20} ×1 conf=None", "kg{valeur: 3, cmp: >} ×1 conf=None", "kg{valeur: 5} ×1 conf=None", "manger{agent: carnivore, patient: rongeur} ×11 conf=None", "manger{agent: chat, patient: mulot} ×4 conf=None", "manger{agent: chat, patient: souris} ×4 conf=None", "manger{agent: renard, patient: mulot} ×3 conf=None", "nager{modalité: possible, agent: pingouin} ×1 conf=None", "voler{agent: aigle} ×3 conf=None", "voler{agent: merle} ×3 conf=None", "voler{agent: moineau} ×3 conf=None", "voler{agent: mésange} ×3 conf=None", "voler{agent: oiseau} ×12 conf=None", "voler{polarité: non, agent: pingouin} ×5 conf=None", "voler{temps: passé, agent: moineau} ×1 conf=None"]
motifs : ["kind+agent[manger]=0.500", "kind+agent[voler]=0.000", "kind+patient[manger]=0.500", "kind+polarité[voler]=0.000", "≈+patient[manger]=0.333", "≈+polarité[voler]=0.000"]
≈ du chat : ["chat{attribut: noir} 0.187", "renard 0.390"]
fill pingouin vole (après la nuit) : Yes oui=12.932 non=5.000 ["non:5.000:voler{polarité: non, agent: pingouin} -polarité-> non", "oui:2.985:pingouin -≈-> aigle ; voler{agent: aigle} -kind-> voler", "oui:2.985:pingouin -≈-> merle ; voler{agent: merle} -kind-> voler", "oui:2.985:pingouin -≈-> mésange ; voler{agent: mésange} -kind-> voler", "oui:3.975:pingouin -≈-> moineau ; voler{agent: moineau} -kind-> voler"]
fill renard mange souris (après la nuit) : Yes oui=12.619 non=-0.000 ["oui:0.996:souris -≈-> mulot ; manger{agent: renard, patient: mulot} -kind-> manger", "oui:3.984:renard -≈-> chat ; manger{agent: chat, patient: souris} -kind-> manger", "oui:7.639:renard -is_a-> carnivore ; souris -is_a-> rongeur ; manger{agent: carnivore, patient: rongeur} -kind-> manger"]
profil du pingouin : ["pingouin -agent-> nager 1", "pingouin -agent-> voler 5", "pingouin -is_a-> oiseau 40"]"#;

/// T11.29 — la prose rejouée (polarité, temps, modalité, groupe, quantités, comparaison, is_a, ≈, la nuit, `fill`, `compare`) donne,
/// rendue par les noms, exactement la sortie d'avant D84 : le vocabulaire de la prose passé en données (ses rôles, ses valeurs, ses
/// règles `parmi` et `par_tête`, ses offices) ne change aucun résultat, au renommage des ids près.
#[test]
fn t11_29_prose_replayed_gives_the_same_results() {
    let after = prose_scenario();
    assert_eq!(after, PROSE_SCENARIO_BEFORE_D84, "\n--- après D84 ---\n{after}");
}

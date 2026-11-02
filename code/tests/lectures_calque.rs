//! Les lectures du calque de travail demandées par F2 et F4 (2 novembre 2026) : D150 (`node_lines`), D151 (`same_name_edges`,
//! `nodes_with_name`), D152 (`neighbors` filtré par un sous-arbre), D153 (la borne entrante par nœud, `incoming_counts`), D154
//! (`form_place_values`). T11.81 à T11.86. Chaque lecture est vérifiée sur la base chargée, à travers une version, sur l'archive mappée et
//! sur deux archives réunies ; T11.86 (ignoré) mesure les cibles chiffrées sur `code-stdlib.rkyv`.
#[path = "common/profile.rs"]
mod profile;
#[path = "common/code_fixture.rs"]
mod code_fixture;
use code_fixture::{code, Code};
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::archive::{compose, ArchivedView, Archives};
use takalaya::layer::Read;
use takalaya::lines::{text_key, GlobalLinesQuery, LinesQuery, NodeLines, FLAG_CALQUE, FLAG_COMPOUND, FLAG_DEPTH_ANCHORED, FLAG_EXISTS, FLAG_RETIRED, FLAG_SPAN, F_CALQUE, F_DEPTH, F_FLAGS, F_ID, F_IN_DEGREE, F_NAME_NODE, F_PARENT, F_PARTS, F_RANK, F_ROLE, F_SPAN_END, F_SPAN_FILE, F_SPAN_START, F_TYPE, LINE_FIELDS, NO_NAME_KEY};
use takalaya::reserved::{DANS, ROLE, TYPE};
use takalaya::{NodeId, TakalayaError};

/// scratch — le dossier des fichiers de test : `TAKALAYA_SCRATCH` sinon le dossier temporaire ; un sous-dossier par test.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::var_os("TAKALAYA_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = root.join(format!("takalaya_calque_{}_{}", std::process::id(), &name[..6]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// La requête des tests : les rôles de structure de la fixture (`fonction`, `argument`, `corps`), les deux attributs, le nom par `attribut:nom`,
/// la profondeur depuis le fichier.
fn query(code: &Code) -> (Vec<NodeId>, Vec<NodeId>, Vec<NodeId>, NodeId) {
    let argument = code.t.general_role(code.argument_1);
    let corps = code.t.general_role(code.corps_1);
    let fichier_type = code.t.calque_type(code.a_py).unwrap();
    (vec![code.fonction_role, argument, corps], vec![code.attribut_nom, code.contexte], vec![code.attribut_nom], fichier_type)
}

fn line_of(lines: &NodeLines, k: usize) -> Vec<u32> {
    lines.line(k).to_vec()
}

// ═══════════════════════════════ T11.81 — D150 : les lignes de nœuds en un appel ═══════════════════════════════

#[test]
fn t11_81_node_lines_on_the_three_readers_and_through_a_version() {
    let mut code = code(false);
    let (structure_roles, attribute_roles, name_roles, fichier_type) = query(&code);
    let t = &mut code.t;
    let q = LinesQuery { structure_roles: Some(&structure_roles), attribute_roles: &attribute_roles, name_roles: &name_roles, depth_type: Some(fichier_type), ..Default::default() };
    let x_read = t.calque_members(code.f_def, None)[0];
    let argument = t.general_role(code.argument_1);
    let corps = t.general_role(code.corps_1);
    let ids = [code.f_def, code.appels[0], code.arguments[0], x_read, code.a_py, code.projet, 999_999, code.x_word];
    let lines = t.node_lines(&ids, &q);
    assert_eq!(lines.len(), ids.len());
    assert_eq!(lines.lines.len(), ids.len() * LINE_FIELDS);
    assert_eq!(lines.offsets.len(), ids.len() + 1);
    // la fonction f : un calque de type fonction, dans a.py par `dans`, profondeur 1 sous le fichier, une partie (corps#1 → la lecture de x : la
    // projection D44 `f →fonction→ appel` ne compte pas, sa cible est un type de schéma), son nom est le sien, son étendue
    let f = line_of(&lines, 0);
    assert_eq!(f[F_ID], code.f_def);
    assert_eq!(f[F_TYPE], code.fonction_type);
    assert_eq!(f[F_FLAGS], FLAG_EXISTS | FLAG_CALQUE | FLAG_SPAN | FLAG_DEPTH_ANCHORED);
    assert_eq!((f[F_PARENT], f[F_ROLE], f[F_RANK]), (code.a_py, DANS, 0));
    assert_eq!(f[F_DEPTH], 1);
    assert_eq!(f[F_CALQUE], code.a_py);
    assert_eq!(f[F_PARTS], 1, "corps#1 → x_read ; la projection vers le type appel n'est pas une partie");
    assert_eq!(f[F_IN_DEGREE] as usize, t.neighbors(&[code.f_def], None, None, true).len() - t.neighbors(&[code.f_def], None, None, false).len(), "le degré entrant = toutes les entrantes (comptes positifs ici)");
    assert_eq!(f[F_NAME_NODE], code.f_def, "un calque porte son nom lui-même");
    assert_eq!((f[F_SPAN_FILE], f[F_SPAN_START], f[F_SPAN_END]), (code.a_py, 0, 23));
    assert_eq!(lines.attributes_of(0), vec![], "f n'a pas d'attribut");
    // l'appel : un composé de type appel, au premier niveau du fichier (aucun parent de structure), deux parties (la fonction, un calque, et
    // l'argument), pas de nom
    let appel = line_of(&lines, 1);
    assert_eq!(appel[F_TYPE], code.appel_type);
    assert_eq!(appel[F_FLAGS], FLAG_EXISTS | FLAG_COMPOUND | FLAG_SPAN | FLAG_DEPTH_ANCHORED);
    assert_eq!((appel[F_PARENT], appel[F_ROLE], appel[F_RANK]), (0, 0, 0));
    assert_eq!((appel[F_DEPTH], appel[F_CALQUE], appel[F_PARTS], appel[F_NAME_NODE]), (1, code.a_py, 2, 0));
    assert_eq!(lines.attributes_of(1), vec![]);
    // l'argument x : une partie de l'appel par `argument` au rang 1 ; zéro partie (ses attributs n'en sont pas, l'octet et l'ancrage non plus) ;
    // son nom est la notion « x » ; ses deux attributs dans l'ordre des tables
    let arg = line_of(&lines, 2);
    assert_eq!(arg[F_TYPE], code.nom_type);
    assert_eq!((arg[F_PARENT], arg[F_ROLE], arg[F_RANK]), (code.appels[0], argument, 1));
    assert_eq!((arg[F_DEPTH], arg[F_CALQUE], arg[F_PARTS], arg[F_NAME_NODE]), (1, code.a_py, 0, code.x_word));
    let mut expected_attributes = vec![(code.attribut_nom, code.x_word), (code.contexte, code.lecture)];
    expected_attributes.sort_unstable();
    assert_eq!(lines.attributes_of(2), expected_attributes, "l'ordre des clés (rôle croissant)");
    // la lecture de x dans le corps de f : son parent est f par `corps` rang 1 (une arête COMPTÉE : le corps d'un calque), profondeur 2
    let read = line_of(&lines, 3);
    assert_eq!((read[F_PARENT], read[F_ROLE], read[F_RANK]), (code.f_def, corps, 1));
    assert_eq!((read[F_DEPTH], read[F_CALQUE], read[F_NAME_NODE]), (2, code.f_def, code.x_word));
    // le fichier : profondeur 0 (il est du type), son parent le projet ; le projet : rien au-dessus, non ancré ; un id inconnu : une ligne à 0
    let a_py = line_of(&lines, 4);
    assert_eq!((a_py[F_TYPE], a_py[F_DEPTH], a_py[F_PARENT], a_py[F_ROLE]), (fichier_type, 0, code.projet, DANS));
    assert_ne!(a_py[F_FLAGS] & FLAG_DEPTH_ANCHORED, 0);
    let projet = line_of(&lines, 5);
    assert_eq!((projet[F_DEPTH], projet[F_PARENT], projet[F_FLAGS] & FLAG_DEPTH_ANCHORED), (0, 0, 0));
    let unknown = line_of(&lines, 6);
    assert_eq!(unknown[F_ID], 999_999);
    assert!(unknown[1..].iter().all(|&value| value == 0), "{unknown:?}");
    // une notion : pas de calque, le nom est elle-même ; son degré entrant compte les attributs qui la visent (toutes familles)
    let x = line_of(&lines, 7);
    assert_eq!((x[F_TYPE], x[F_FLAGS], x[F_PARENT], x[F_NAME_NODE]), (0, FLAG_EXISTS, 0, code.x_word));
    assert!(x[F_IN_DEGREE] >= 5, "cinq `attribut:nom` au moins : {}", x[F_IN_DEGREE]);
    // sans type de profondeur : la profondeur jusqu'à la racine ; sans rôles de structure : tout rôle non réservé qui n'est pas un attribut
    let plain = LinesQuery { attribute_roles: &attribute_roles, ..Default::default() };
    let plain_lines = t.node_lines(&[code.a_py, code.projet, x_read, code.appels[0]], &plain);
    assert_eq!((plain_lines.line(0)[F_DEPTH], plain_lines.line(1)[F_DEPTH], plain_lines.line(2)[F_DEPTH]), (1, 0, 3));
    assert_eq!(plain_lines.line(0)[F_FLAGS] & FLAG_DEPTH_ANCHORED, 0);
    assert_eq!(plain_lines.line(3)[F_PARTS], 2);
    // à travers une version : un composé neuf a sa ligne ; un composé retiré n'a plus de partie et n'est plus le parent de son argument
    let v = t.open_version(Some(code.a_py)).unwrap();
    let neuf = t.version_occurrence_in(v, code.a_py, code.appel_type, &[(code.fonction_role, code.f_def), (code.argument_1, code.arguments[1])]).unwrap();
    let in_version = t.version_node_lines(v, &[neuf, code.appels[0], code.arguments[0]], &q).unwrap();
    assert_eq!((in_version.line(0)[F_TYPE], in_version.line(0)[F_PARTS], in_version.line(0)[F_CALQUE]), (code.appel_type, 2, code.a_py));
    assert_eq!(in_version.line(0)[F_FLAGS] & (FLAG_EXISTS | FLAG_COMPOUND), FLAG_EXISTS | FLAG_COMPOUND);
    t.version_retire(v, code.appels[0]).unwrap();
    let retired = t.version_node_lines(v, &[code.appels[0], code.arguments[0]], &q).unwrap();
    assert_eq!((retired.line(0)[F_FLAGS] & FLAG_RETIRED, retired.line(0)[F_PARTS]), (FLAG_RETIRED, 0), "retiré : plus de partie");
    assert_eq!(retired.line(1)[F_PARENT], 0, "l'argument du composé retiré n'a plus de parent vivant");
    assert_eq!(t.node_lines(&[code.appels[0]], &q).line(0)[F_PARTS], 2, "la base ne voit pas la version");
    assert_eq!(t.version_node_lines(99, &[neuf], &q).err(), Some(TakalayaError::NoVersion(99)));
    t.drop_version(v).unwrap();
    // la forme compacte
    let (packed_lines, packed_attributes, packed_offsets, _) = lines.pack();
    assert_eq!((packed_lines.len(), packed_attributes.len(), packed_offsets.len()), (ids.len() * LINE_FIELDS * 4, lines.attributes.len() * 4, (ids.len() + 1) * 4));
    assert_eq!(&packed_lines[..4], &code.f_def.to_le_bytes());
    // l'archive : les mêmes lignes pour chaque id de la base
    let path = scratch("t11_81_code.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    assert_eq!(view.node_lines(&every, &q), t.node_lines(&every, &q), "l'archive rend les mêmes lignes que la base");
    assert_eq!(view.node_lines(&every, &plain), t.node_lines(&every, &plain));
    // deux archives (D137) : la base 1 a d'autres ids pour le schéma ; la requête en ids globaux de la base 0 est traduite par le nom
    let other = self::code(true);
    let other_path = scratch("t11_81_other.rkyv");
    other.t.save(&other_path).unwrap();
    let archives = Archives::open(&[&path, &other_path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    let global_query = GlobalLinesQuery { structure_roles: Some(structure_roles.iter().map(|&r| r as u64).collect()), attribute_roles: attribute_roles.iter().map(|&r| r as u64).collect(), name_roles: name_roles.iter().map(|&r| r as u64).collect(), depth_type: Some(fichier_type as u64), ..Default::default() };
    let global = archives.node_lines(&[g(other.arguments[0]), code.f_def as u64, compose(7, 1)], &global_query);
    let other_arg = &global.lines[..LINE_FIELDS];
    assert_eq!(other_arg[F_ID], g(other.arguments[0]));
    assert_eq!(archives.name(other_arg[F_TYPE]), Some("nom"), "le type garde l'id de sa base : comparer par le nom");
    assert_eq!(other_arg[F_PARENT], g(other.appels[0]));
    assert_eq!(archives.name(other_arg[F_ROLE]), Some("argument"));
    assert_eq!((other_arg[F_RANK], other_arg[F_DEPTH], other_arg[F_CALQUE], other_arg[F_NAME_NODE]), (1u64, 1u64, g(other.a_py), g(other.x_word)));
    assert_eq!(other_arg[F_SPAN_FILE], g(other.a_py));
    assert_eq!(global.offsets, vec![0, 2, 2, 2]);
    assert_eq!(global.attributes.len(), 4);
    assert!(matches!(archives.name(global.attributes[0]), Some("attribut:nom") | Some("attribut:contexte")));
    let f0 = &global.lines[LINE_FIELDS..2 * LINE_FIELDS];
    assert_eq!((f0[F_ID], f0[F_PARENT], f0[F_DEPTH]), (code.f_def as u64, code.a_py as u64, 1u64), "un id de la base 0 est un id global nu");
    assert!(global.lines[2 * LINE_FIELDS + 1..].iter().all(|&value| value == 0), "une base qui n'existe pas : une ligne à 0");
    let (packed, _, _, _) = global.pack();
    assert_eq!(packed.len(), 3 * LINE_FIELDS * 8);
}

// ═══════════════════════════════ T11.82 — D151 : l'arête « même nom / même texte » ═══════════════════════════════

#[test]
fn t11_82_same_name_edges_and_nodes_with_name() {
    let mut code = code(false);
    let t = &mut code.t;
    let name_roles = [code.attribut_nom];
    let x_read = t.calque_members(code.f_def, None)[0];
    // les clés : les quatre arguments, la lecture de x et la notion « x » ont la même clé (le texte « x ») ; f et la notion « f » aussi ; un appel
    // n'a pas de clé
    let f_word = t.intern("f").unwrap();
    let keys = t.name_keys(&[code.arguments[0], code.arguments[3], x_read, code.x_word, code.f_def, f_word, code.appels[0], 999_999], &name_roles);
    assert_eq!(keys[0], text_key("x"));
    assert!(keys[..4].iter().all(|&key| key == keys[0]), "{keys:?} ; x = {}", text_key("x"));
    assert_eq!(keys[4], text_key("f"));
    assert_eq!(keys[4], keys[5]);
    assert_ne!(keys[0], keys[4]);
    assert_eq!((keys[6], keys[7]), (NO_NAME_KEY, NO_NAME_KEY));
    // sans rôle de nom : seuls les nœuds nommés (calques, notions) ont une clé
    assert_eq!(t.name_keys(&[code.arguments[0], code.f_def], &[]), vec![NO_NAME_KEY, text_key("f")]);
    // les arêtes : pour chaque a de A, les b de B de même clé, b ≠ a, dans l'ordre de A puis de B
    let edges = t.same_name_edges(&[code.arguments[0], code.appels[0], code.f_def], &[x_read, code.arguments[1], code.appels[1], code.arguments[0], code.f_def, code.arguments[1]], &name_roles);
    assert_eq!(edges, vec![(code.arguments[0], x_read), (code.arguments[0], code.arguments[1])], "l'argument lui-même et le doublon de B écartés ; l'appel et f sans paire");
    assert_eq!(t.same_name_edges(&[], &[x_read], &name_roles), vec![]);
    // nodes_with_name : par les tables, les occurrences dont `attribut:nom` vise la notion « x », et les nœuds que le texte nomme dans une portée
    let mut in_a: Vec<NodeId> = vec![x_read, code.arguments[0], code.arguments[1], code.arguments[2]];
    in_a.sort_unstable();
    assert_eq!(t.nodes_with_name("x", &name_roles, Some(code.a_py)), in_a, "les quatre occurrences de x dans a.py, pas celle de b.py");
    let mut all_x = in_a.clone();
    all_x.push(code.arguments[3]);
    all_x.sort_unstable();
    assert_eq!(t.nodes_with_name("x", &name_roles, None), all_x);
    assert_eq!(t.nodes_with_name("f", &name_roles, None), vec![code.f_def], "la fonction f, nommée dans la portée de a.py");
    assert_eq!(t.nodes_with_name("f", &name_roles, Some(code.b_py)), Vec::<NodeId>::new());
    assert_eq!(t.nodes_with_name("inconnu", &name_roles, None), Vec::<NodeId>::new());
    assert_eq!(t.nodes_with_name("x", &[], Some(code.a_py)), Vec::<NodeId>::new(), "sans rôle de nom, seules les dénotations de portée");
    // à travers une version : un argument neuf nommé « x » entre dans les arêtes
    let v = t.open_version(Some(code.b_py)).unwrap();
    let neuf = t.version_occurrence_in(v, code.b_py, code.nom_type, &[(code.attribut_nom, code.x_word), (code.contexte, code.lecture)]).unwrap();
    assert_eq!(t.version_same_name_edges(v, &[neuf], &[code.arguments[0], code.appels[0]], &name_roles).unwrap(), vec![(neuf, code.arguments[0])]);
    assert_eq!(t.same_name_edges(&[neuf], &[code.arguments[0]], &name_roles), vec![], "la base ne connaît pas le nœud neuf");
    t.drop_version(v).unwrap();
    // l'archive : les mêmes réponses
    let path = scratch("t11_82_code.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    assert_eq!(view.name_keys(&every, &name_roles), t.name_keys(&every, &name_roles));
    assert_eq!(view.same_name_edges(&every, &every, &name_roles), t.same_name_edges(&every, &every, &name_roles));
    assert_eq!(view.nodes_with_name("x", &name_roles, Some(code.a_py)), in_a);
    assert_eq!(view.nodes_with_name("f", &name_roles, None), vec![code.f_def]);
    // deux archives : la clé est l'empreinte du texte, donc un argument « x » de la base 1 s'apparie à ceux de la base 0 ; les rôles traduits
    let other = self::code(true);
    let other_path = scratch("t11_82_other.rkyv");
    other.t.save(&other_path).unwrap();
    let archives = Archives::open(&[&path, &other_path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    let global_roles = [code.attribut_nom as u64];
    assert_eq!(archives.same_name_edges(&[g(other.arguments[0])], &[code.arguments[0] as u64, code.appels[0] as u64, g(other.f_def)], &global_roles), vec![(g(other.arguments[0]), code.arguments[0] as u64)]);
    assert_eq!(archives.name_keys(&[g(other.f_def), code.f_def as u64, compose(9, 1)], &global_roles), vec![text_key("f"), text_key("f"), NO_NAME_KEY]);
    let mut both = archives.nodes_with_name("f", &global_roles, None);
    both.sort_unstable();
    assert_eq!(both, vec![code.f_def as u64, g(other.f_def)]);
    assert_eq!(archives.nodes_with_name("x", &global_roles, Some(g(other.b_py))), vec![g(other.arguments[3])]);
}

// ═══════════════════════════════ T11.83 — D152 : le voisinage filtré par un sous-arbre ═══════════════════════════════

#[test]
fn t11_83_neighbors_within_a_subtree() {
    let (structure, stats) = (FAMILIES.structure, FAMILIES.stats);
    let mut code = code(false);
    let t = &mut code.t;
    let x_read = t.calque_members(code.f_def, None)[0];
    let all_in = t.neighbors(&[code.f_def], Some(&[structure]), None, true);
    assert_eq!(all_in.len(), 5, "l'occurrence ancrée et quatre appels");
    // dans a.py : l'appel de b.py disparaît ; dans b.py : seul l'appel de b.py ; dans f : seule l'occurrence ancrée
    let in_a = t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, Some(code.a_py), None);
    assert_eq!(in_a, all_in[..4].to_vec(), "les trois appels de a.py et la lecture de x (dans f, dans a.py)");
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, Some(code.b_py), None), vec![(code.appels[3], code.fonction_role, code.f_def, structure)]);
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, Some(code.f_def), None), vec![(x_read, DANS, code.f_def, structure)]);
    // les sortantes de l'appel de b.py vues depuis a.py : `fonction → f` (f est dans a.py) ; l'argument (dans b.py), la tête (un type, hors de tout
    // fichier), l'ancrage (b.py) et l'octet sont filtrés
    let appel_b = code.appels[3];
    let out_b = t.neighbors_filtered(&[appel_b], None, None, false, Some(code.a_py), None);
    assert_eq!(out_b, vec![(appel_b, code.fonction_role, code.f_def, structure)]);
    assert!(t.neighbors(&[appel_b], None, None, false).len() > 3);
    // les sortantes comptées de f vues depuis f : le corps (x_read est dans f) ; la projection vers le type appel est filtrée
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[stats]), None, false, Some(code.f_def), None), vec![(code.f_def, code.corps_1, x_read, stats)]);
    // un sous-arbre qui n'est pas un calque : rien n'y est, sauf lui-même
    assert_eq!(t.neighbors_filtered(&[code.appels[0]], None, None, true, Some(code.x_word), None), vec![]);
    assert_eq!(t.neighbors_filtered(&[code.arguments[0]], Some(&[structure]), None, true, Some(code.appels[0]), None), vec![(code.appels[0], code.argument_1, code.arguments[0], structure)], "le composé lui-même est dans son sous-arbre");
    // sans filtre : la même liste que `neighbors`, pour toute la base
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    assert_eq!(t.neighbors_filtered(&every, None, None, true, None, None), t.neighbors(&every, None, None, true));
    // à travers une version : un appel retiré dans a.py n'y est plus
    let v = t.open_version(Some(code.a_py)).unwrap();
    t.version_retire(v, code.appels[0]).unwrap();
    assert_eq!(t.version_neighbors_filtered(v, &[code.f_def], Some(&[structure]), None, true, Some(code.a_py), None).unwrap(), [vec![all_in[0]], all_in[2..4].to_vec()].concat());
    assert_eq!(t.version_neighbors_filtered(99, &[code.f_def], None, None, true, None, None).err(), Some(TakalayaError::NoVersion(99)));
    t.drop_version(v).unwrap();
    // l'archive et deux archives
    let path = scratch("t11_83_code.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    assert_eq!(view.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, Some(code.a_py), None), in_a);
    assert_eq!(view.neighbors_filtered(&every, None, None, true, Some(code.a_py), None), t.neighbors_filtered(&every, None, None, true, Some(code.a_py), None));
    let other = self::code(true);
    let other_path = scratch("t11_83_other.rkyv");
    other.t.save(&other_path).unwrap();
    let archives = Archives::open(&[&path, &other_path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    let global_in_b = archives.neighbors_filtered(&[g(other.f_def)], Some(&[structure]), None, true, Some(g(other.b_py)), None);
    assert_eq!(global_in_b, vec![(g(other.appels[3]), g(other.fonction_role), g(other.f_def), structure)]);
    assert_eq!(archives.neighbors_filtered(&[g(other.f_def)], None, None, true, Some(code.a_py as u64), None), vec![], "le sous-arbre est dans l'autre base : rien n'y mène");
    // une version sur l'archive (D149)
    let av = view.open_version(Some(code.a_py)).unwrap();
    view.version_retire(av, code.appels[1]).unwrap();
    assert_eq!(view.version_neighbors_filtered(av, &[code.f_def], Some(&[structure]), None, true, Some(code.a_py), None).unwrap(), [all_in[..2].to_vec(), all_in[3..4].to_vec()].concat());
    view.drop_version(av).unwrap();
}

// ═══════════════════════════════ T11.84 — D153 : la borne par nœud sur les arêtes entrantes ═══════════════════════════════

#[test]
fn t11_84_incoming_limit_per_node_and_incoming_counts() {
    let (structure, stats) = (FAMILIES.structure, FAMILIES.stats);
    let mut code = code(false);
    let t = &mut code.t;
    let all_in = t.neighbors(&[code.f_def], Some(&[structure]), None, true);
    // les deux premières entrantes dans l'ordre des clés (famille, rôle, source croissante) : l'occurrence ancrée (`dans`), puis le premier appel
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, None, Some(2)), all_in[..2].to_vec());
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, None, Some(0)), vec![], "zéro entrante");
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, None, Some(100)), all_in);
    // les deux bornes se cumulent : la plus petite vaut ; `limit` seul borne aussi les sortantes
    let out = t.neighbors(&[code.f_def], None, None, false);
    let bounded = t.neighbors_filtered(&[code.f_def], None, Some(3), true, None, Some(2));
    assert_eq!(bounded, [out[..3].to_vec(), t.neighbors(&[code.f_def], None, None, true)[out.len()..out.len() + 2].to_vec()].concat());
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), Some(1), true, None, Some(3)), all_in[..1].to_vec());
    // la borne vaut par nœud : deux nœuds, deux fois k
    let two = t.neighbors_filtered(&[code.f_def, code.x_word], Some(&[structure]), None, true, None, Some(1));
    assert_eq!(two.len(), 2);
    assert_eq!(two[0], all_in[0]);
    assert_eq!(two[1].2, code.x_word);
    // avec le sous-arbre : les k premières DANS le sous-arbre (l'appel de b.py sauté, pas compté)
    assert_eq!(t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, Some(code.b_py), Some(1)), vec![(code.appels[3], code.fonction_role, code.f_def, structure)]);
    // les comptes entrants, sans parcourir : par famille, toutes familles, un inconnu
    assert_eq!(t.incoming_counts(&[code.f_def], Some(&[structure])), vec![5]);
    assert_eq!(t.incoming_counts(&[code.f_def], None), vec![t.neighbors(&[code.f_def], None, None, true).len() - t.neighbors(&[code.f_def], None, None, false).len()]);
    assert_eq!(t.incoming_counts(&[code.f_def], Some(&[stats])), vec![0], "f ne reçoit aucune arête comptée dans la fixture");
    assert_eq!(t.incoming_counts(&[999_999, code.x_word], Some(&[structure])), vec![0, 5], "la notion x : cinq `attribut:nom`");
    // la coupe se lit en comparant : 2 rendues, 5 comptées
    let cut = t.neighbors_filtered(&[code.f_def], Some(&[structure]), None, true, None, Some(2));
    assert!(cut.len() < t.incoming_counts(&[code.f_def], Some(&[structure]))[0]);
    // un composé retiré dans une version : compté dans la table (il y reste), mais pas rendu
    let v = t.open_version(Some(code.a_py)).unwrap();
    t.version_retire(v, code.appels[0]).unwrap();
    assert_eq!(t.version_neighbors_filtered(v, &[code.f_def], Some(&[structure]), None, true, None, Some(2)).unwrap(), vec![all_in[0], all_in[2]]);
    t.drop_version(v).unwrap();
    // l'archive : les mêmes réponses ; les tranches par recherche dichotomique donnent les mêmes comptes que la base
    let path = scratch("t11_84_code.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    assert_eq!(view.incoming_counts(&every, None), t.incoming_counts(&every, None));
    assert_eq!(view.incoming_counts(&every, Some(&[structure])), t.incoming_counts(&every, Some(&[structure])));
    assert_eq!(view.neighbors_filtered(&every, None, None, true, None, Some(2)), t.neighbors_filtered(&every, None, None, true, None, Some(2)));
    let other = self::code(true);
    let other_path = scratch("t11_84_other.rkyv");
    other.t.save(&other_path).unwrap();
    let archives = Archives::open(&[&path, &other_path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    assert_eq!(archives.incoming_counts(&[g(other.f_def), code.f_def as u64, compose(5, 1)], Some(&[structure])), vec![5, 5, 0]);
    assert_eq!(archives.neighbors_filtered(&[g(other.f_def)], Some(&[structure]), None, true, None, Some(1)).len(), 1);
}

// ═══════════════════════════════ T11.85 — D154 : la valeur la plus fréquente à chaque place d'une forme ═══════════════════════════════

#[test]
fn t11_85_form_place_values() {
    let mut code = code(false);
    // une seconde valeur à la place 0 des occurrences `nom` : une lecture de y dans f (cinq x, un y)
    let y_read = code.t.occurrence_in(code.f_def, code.nom_type, &[(code.attribut_nom, code.y_word), (code.contexte, code.lecture)], code.a_py, 10, 11).unwrap();
    let t = &code.t;
    let index = t.form_index(&[code.contexte]);
    let key = index.key_of(code.appels[0]).unwrap();
    assert_eq!(index.count_of_form(key), 4, "les quatre appels `f(x)` ont la même forme");
    // la place 0 : la seule feuille libre des appels est `x` (f est un calque : pas une feuille ; le contexte est fixé) : quatre fois
    assert_eq!(t.form_place_values(&index, key, 0, &[code.contexte], Some(3), None), (vec![(code.x_word, 4)], 4));
    assert_eq!(t.form_place_values(&index, key, 1, &[code.contexte], None, None), (vec![], 4), "pas de seconde feuille");
    assert_eq!(t.form_place_values(&index, key, 0, &[code.contexte], Some(3), Some(2)), (vec![(code.x_word, 2)], 2), "un échantillon : les deux premiers composés");
    assert_eq!(t.form_place_values(&index, 12_345, 0, &[code.contexte], None, None), (vec![], 0), "une clé inconnue");
    // sans rôle fixé : le contexte devient une feuille ; place 0 = x, place 1 = lecture
    let loose = t.form_index(&[]);
    let loose_key = loose.key_of(code.appels[0]).unwrap();
    assert_eq!(t.form_place_values(&loose, loose_key, 1, &[], None, None), (vec![(code.lecture, 4)], 4));
    // deux valeurs à une place : les occurrences `nom` (x ou y) : le tri par compte décroissant puis id
    let index2 = &index;
    let nom_key = index2.key_of(y_read).unwrap();
    assert_eq!(index2.key_of(code.arguments[0]), Some(nom_key));
    let (values, scanned) = t.form_place_values(index2, nom_key, 0, &[code.contexte], None, None);
    assert_eq!(scanned, 6, "cinq occurrences de x, une de y");
    assert_eq!(values, vec![(code.x_word, 5), (code.y_word, 1)]);
    assert_eq!(t.form_place_values(index2, nom_key, 0, &[code.contexte], Some(1), None).0, vec![(code.x_word, 5)]);
    // l'archive : les mêmes réponses avec un index construit sur l'archive
    let path = scratch("t11_85_code.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let archive_index = view.form_index(&[code.contexte]);
    assert_eq!(view.form_place_values(&archive_index, nom_key, 0, &[code.contexte], None, None), (values, 6));
    assert_eq!(view.form_place_values(&archive_index, key, 0, &[code.contexte], Some(3), None), (vec![(code.x_word, 4)], 4));
}

// ═══════════════════════════════ T11.86 — les mesures (ignoré : `--release -- --ignored --nocapture`) ═══════════════════════════════

/// stdlib_path — `code-stdlib.rkyv` de Cortex, en lecture seule ; le test est sauté sans elle.
fn stdlib_path() -> Option<PathBuf> {
    let path = PathBuf::from("../../poc/data/takalaya/code-stdlib.rkyv");
    path.is_file().then_some(path)
}

/// best_of — Ce qu'elle fait : le meilleur de `rounds` tours d'une lecture, et son résultat.
fn best_of<T>(rounds: usize, mut read: impl FnMut() -> T) -> (std::time::Duration, T) {
    let started = Instant::now();
    let mut result = read();
    let mut best = started.elapsed();
    for _ in 1..rounds {
        let started = Instant::now();
        result = read();
        best = best.min(started.elapsed());
    }
    (best, result)
}

#[test]
#[ignore]
fn t11_86_performance_on_code_stdlib() {
    let Some(stdlib) = stdlib_path() else {
        println!("T11.86 : code-stdlib.rkyv absente, sauté");
        return;
    };
    let view = ArchivedView::open(&stdlib).unwrap();
    let allocated = view.allocated();
    let schema = view.root_calques().into_iter().find(|&c| view.name(c) == Some("schéma:python")).expect("le schéma Python");
    // la requête de Cortex : les rôles du schéma sans les `attribut:` ni les renvois ; les attributs ; le nom par `attribut:nom` puis `attribut:texte`
    let renvois = ["référence", "appelle", "attribut_de", "importe", "hérite"];
    let mut structure_roles: Vec<NodeId> = Vec::new();
    let mut attribute_roles: Vec<NodeId> = Vec::new();
    for entry in view.calque_members(schema, None) {
        if !view.is(entry, ROLE) {
            continue;
        }
        let Some(name) = view.name(entry) else { continue };
        if name.starts_with("attribut:") {
            attribute_roles.push(entry);
        } else if !renvois.contains(&name) && !name.contains('#') {
            structure_roles.push(entry);
        }
    }
    let name_roles: Vec<NodeId> = ["attribut:nom", "attribut:texte"].iter().filter_map(|name| view.schema_entry(schema, name, ROLE)).collect();
    let fichier_type = view.schema_entry(schema, "fichier", TYPE);
    let fonction_type = view.schema_entry(schema, "fonction", TYPE).expect("le type fonction");
    let query = LinesQuery { structure_roles: Some(&structure_roles), attribute_roles: &attribute_roles, name_roles: &name_roles, depth_type: fichier_type, ..Default::default() };
    println!("T11.86 : {} rôles de structure, {} attributs, {} rôles de nom, type fichier {fichier_type:?}", structure_roles.len(), attribute_roles.len(), name_roles.len());
    // 1. D150 : 2 000 composés (le même échantillon que T11.78), puis 2 000 fonctions
    let compounds: Vec<NodeId> = (1..allocated).filter(|&node_id| view.is_compound(node_id)).step_by(97).take(2000).collect();
    let functions: Vec<NodeId> = (1..allocated).filter(|&node_id| view.calque_type(node_id) == Some(fonction_type)).take(2000).collect();
    for (label, sample) in [("2 000 composés", &compounds), ("2 000 fonctions", &functions)] {
        let (best, lines) = best_of(5, || view.node_lines(sample, &query));
        let typed = (0..lines.len()).filter(|&k| lines.line(k)[F_TYPE] != 0).count();
        let parented = (0..lines.len()).filter(|&k| lines.line(k)[F_PARENT] != 0).count();
        let named = (0..lines.len()).filter(|&k| lines.line(k)[F_NAME_NODE] != 0).count();
        let (pack_time, packed) = best_of(3, || lines.pack());
        println!("T11.86 D150 node_lines ({label}) : meilleur tour {best:?} ({:.0} ns par nœud ; cible < 1 ms) ; typés {typed}, avec parent {parented}, nommés {named}, {} attributs ; pack {pack_time:?} ({} octets)", best.as_nanos() as f64 / sample.len() as f64, lines.attributes.len() / 2, packed.0.len() + packed.1.len() + packed.2.len());
    }
    // 1a. les variantes de la requête, pour savoir ce que chaque champ coûte
    for (label, variant) in [
        ("sans profondeur", LinesQuery { depth_type: None, ..query }),
        ("sans attributs ni noms", LinesQuery { attribute_roles: &[], name_roles: &[], ..query }),
        ("sans rôles de structure (tout rôle non réservé)", LinesQuery { structure_roles: None, ..query }),
        ("rien que le type", LinesQuery::default()),
    ] {
        let (best, _) = best_of(5, || view.node_lines(&compounds, &variant));
        println!("T11.86 D150 node_lines (2 000 composés, {label}) : {best:?}");
    }
    // 1b. le détail des lectures par nœud, pour savoir où va la microseconde
    {
        let sample = &compounds;
        let (t_exists, _) = best_of(5, || sample.iter().filter(|&&n| view.exists(n)).count());
        let (t_out, _) = best_of(5, || sample.iter().map(|&n| view.edges_out(n).len()).sum::<usize>());
        let (t_slices, _) = best_of(5, || sample.iter().map(|&n| view.in_slices(n).len()).sum::<usize>());
        let (t_degree, _) = best_of(5, || sample.iter().map(|&n| view.in_degree(n)).sum::<usize>());
        let (t_count, _) = best_of(5, || sample.iter().filter_map(|&n| view.compound_count(n)).count());
        let (t_span, _) = best_of(5, || sample.iter().filter_map(|&n| view.span(n)).count());
        let (t_name, _) = best_of(5, || sample.iter().filter_map(|&n| view.name(n)).count());
        let (t_type, _) = best_of(5, || sample.iter().filter_map(|&n| view.calque_type(n)).count());
        let (t_parent, _) = best_of(5, || sample.iter().filter_map(|&n| view.calque_parent(n)).count());
        let (t_first, _) = best_of(5, || sample.iter().filter_map(|&n| view.first_source_of_family(n, 0, structure_roles[0])).count());
        println!("T11.86 D150 détail (2 000 composés) : exists {t_exists:?}, edges_out {t_out:?}, in_slices {t_slices:?}, in_degree {t_degree:?}, compound_count {t_count:?}, span {t_span:?}, name {t_name:?}, calque_type {t_type:?}, calque_parent {t_parent:?}, first_source {t_first:?}");
    }
    // 2. D151 : 500 × 500
    let (a, b) = (&compounds[..500], &compounds[500..1000]);
    let (best, edges) = best_of(5, || view.same_name_edges(a, b, &name_roles));
    println!("T11.86 D151 same_name_edges (500 × 500) : meilleur tour {best:?} (cible < 2 ms) ; {} arêtes", edges.len());
    let (best, keys) = best_of(5, || view.name_keys(&compounds, &name_roles));
    println!("T11.86 D151 name_keys (2 000) : {best:?} ; {} clés non nulles", keys.iter().filter(|&&key| key != NO_NAME_KEY).count());
    for text in ["self", "version", "len"] {
        let (best, found) = best_of(3, || view.nodes_with_name(text, &name_roles, None));
        let (best_in, found_in) = best_of(3, || view.nodes_with_name(text, &name_roles, Some(functions[0])));
        println!("T11.86 D151 nodes_with_name({text:?}) : {} nœuds en {best:?} ; dans la première fonction : {} en {best_in:?}", found.len(), found_in.len(), );
    }
    // 3. D152 : les fonctions d'un fichier, filtrées par leur fichier
    let (file, in_file) = functions
        .iter()
        .filter_map(|&f| view.calque_path(f).into_iter().find(|&c| view.calque_type(c) == fichier_type))
        .map(|file| (file, view.calque_members(file, Some(fonction_type))))
        .find(|(_, members)| members.len() >= 10)
        .expect("un fichier avec dix fonctions");
    let (plain, all) = best_of(5, || view.neighbors(&in_file, None, None, true));
    let (filtered, kept) = best_of(5, || view.neighbors_filtered(&in_file, None, None, true, Some(file), None));
    println!("T11.86 D152 neighbors_filtered ({} fonctions du fichier {:?}) : sans filtre {} arêtes en {plain:?} ; dans le fichier {} arêtes en {filtered:?}", in_file.len(), view.name(file), all.len(), kept.len());
    let (filtered_all, kept_all) = best_of(3, || view.neighbors_filtered(&functions, None, None, true, Some(file), None));
    println!("T11.86 D152 neighbors_filtered (2 000 fonctions, dans un seul fichier) : {} arêtes en {filtered_all:?}", kept_all.len());
    // 4. D153 : un natif très référencé
    let natives: Vec<(usize, NodeId, String)> = ["len", "None", "self", "str"].iter().flat_map(|word| view.search_words(word, Some(20))).map(|(_, node_id, name)| (view.in_degree(node_id), node_id, name)).collect();
    let (degree, native, name) = natives.into_iter().max().expect("un natif");
    let (bounded, few) = best_of(5, || view.neighbors_filtered(&[native], None, None, true, None, Some(16)));
    let (counting, counts) = best_of(5, || view.incoming_counts(&[native], None));
    println!("T11.86 D153 un natif {name:?} (#{native}, degré entrant {degree}) : 16 entrantes en {bounded:?} ({} rendues) ; incoming_counts {counts:?} en {counting:?}", few.len());
    let (full, everything) = best_of(1, || view.neighbors(&[native], None, None, true));
    println!("T11.86 D153 le même natif sans borne : {} arêtes en {full:?}", everything.len());
    // 5. D154 : les valeurs à la place 0 de la forme la plus fréquente parmi les 2 000 composés
    let started = Instant::now();
    let index = view.form_index(&name_roles[1..]);
    println!("T11.86 D154 index des formes : {} composés en {:?}", index.len(), started.elapsed());
    let mut by_count: Vec<(usize, u64)> = compounds.iter().filter_map(|&c| index.key_of(c)).map(|key| (index.count_of_form(key), key)).collect();
    by_count.sort_unstable();
    by_count.dedup();
    for &(count, key) in by_count.iter().rev().take(2) {
        let (best, (values, scanned)) = best_of(3, || view.form_place_values(&index, key, 0, &name_roles[1..], Some(5), Some(2000)));
        let shown: Vec<String> = values.iter().map(|&(node_id, n)| format!("{}×{n}", view.name(node_id).unwrap_or("?"))).collect();
        println!("T11.86 D154 form_place_values (forme de {count} composés, 2 000 lus → {scanned}) : {best:?} ; place 0 : {shown:?}");
    }
}

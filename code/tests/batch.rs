//! D129 — l'écriture par lots nommés (`write_batch`) : la même base, octet pour octet, que les appels un à un dans le même ordre.
use takalaya::batch::{BatchOp, BatchResult, Name};
use takalaya::{Families, Takalaya, TakalayaError};

const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };

fn quantity_name<'a>(key: &'a str, date: u32, value: &'a str) -> Name<'a> {
    Name::Cached(key, Box::new(Name::Quantity(Box::new(Name::Id(date)), Box::new(Name::Number(value)), None)))
}

/// T12.2 `write_batch_equals_one_by_one` — À quoi ça sert (D129) : un lot qui passe par tous les chemins donne exactement la base des
/// appels un à un que fait l'écrivain de Cortex (qui garde ses mots, ses rôles et ses dates en cache).
/// Exemple : un titre (`intern_in("doc", …)`), un lien entre deux mots neufs, un lien vers une date (`quantity(date, number(…))`, une
/// seule fois par texte de date ; deux textes de même valeur appellent `quantity` deux fois : la seconde compte une lecture), un événement
/// dont une partie est répétée, nié, avec sa provenance, le même événement relu (pas d'id neuf), un lien réflexif refusé, une valeur
/// fermée refusée (`polarité: un mot`), une référence à une opération sans id refusée — et le reste du lot écrit après chaque refus.
/// Ce qu'elle fait : deux bases neuves ; l'une par les appels un à un, l'autre par `write_batch` ; les résultats comparés aux ids et
/// aux refus des appels un à un ; les deux fichiers sauvés, égaux octet pour octet.
#[test]
fn write_batch_equals_one_by_one() {
    let dir = std::env::temp_dir().join(format!("takalaya_batch_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    // ── un à un, comme l'écrivain de Cortex ──
    let mut one = Takalaya::new("en", FAMILIES);
    let prose = one.prose().unwrap();
    let date = one.intern("date").unwrap();
    let (polarite, non) = (one.vocabulary_id("polarité").unwrap(), one.vocabulary_id("non").unwrap());
    let doc = one.intern_in("doc", "Fame (1936 film)").unwrap();
    let (fame, alias, film) = (one.intern("fame").unwrap(), one.role("alias").unwrap(), one.intern("fame (1936 film)").unwrap());
    one.accumulate(fame, alias, film, 1).unwrap();
    let (naissance, number_1877) = (one.role("naissance").unwrap(), one.number("18770513").unwrap());
    let q1877 = one.quantity(date, number_1877, None).unwrap();
    one.accumulate(film, naissance, q1877, 1).unwrap();
    // « d:1877-5-13 » : un autre texte, la même valeur ; l'écrivain de Cortex appelle `quantity` une seconde fois (la lecture comptée)
    let number_again = one.number("18770513").unwrap();
    let q_again = one.quantity(date, number_again, None).unwrap();
    assert_eq!(q_again, q1877);
    one.accumulate(fame, naissance, q_again, 1).unwrap();
    let (agent, brabin, moment) = (one.role("agent").unwrap(), one.intern("charles brabin").unwrap(), one.role("moment").unwrap());
    let direct = one.intern("direct").unwrap();
    let before = one.allocated();
    let event = one.event(direct, &[(agent, brabin), (moment, q1877), (polarite, non)]).unwrap();
    let event_new = one.allocated() != before;
    one.add_provenance(event, doc);
    let before = one.allocated();
    let event_again = one.event(direct, &[(agent, brabin), (moment, q1877), (polarite, non)]).unwrap();
    let event_again_new = one.allocated() != before;
    one.add_provenance(event_again, doc);
    let reflexive = one.accumulate(fame, alias, fame, 1).unwrap_err().to_string();
    let army = one.intern("army").unwrap();
    let closed = one.event(direct, &[(agent, army), (polarite, army)]).unwrap_err().to_string();
    let (patient, dam) = (one.role("patient").unwrap(), one.intern("dam").unwrap());
    one.accumulate(army, patient, dam, 2).unwrap();
    one.save(&dir.join("un_a_un.rkyv")).unwrap();
    let _ = prose;

    // ── le même travail en un lot ──
    let mut batch = Takalaya::new("en", FAMILIES);
    batch.prose().unwrap();
    let date_batch = batch.intern("date").unwrap();
    assert_eq!(date_batch, date);
    let ops = vec![
        BatchOp::Resolve(Name::In("doc", "Fame (1936 film)")),
        BatchOp::Accumulate(Name::Word("fame"), Name::Role("alias"), Name::Word("fame (1936 film)"), 1),
        BatchOp::Accumulate(Name::Word("fame (1936 film)"), Name::Role("naissance"), quantity_name("d:1877-05-13", date, "18770513"), 1),
        BatchOp::Accumulate(Name::Word("fame"), Name::Role("naissance"), quantity_name("d:1877-5-13", date, "18770513"), 1),
        // une partie répétée n'est écrite qu'une fois ; la date déjà gardée sous sa clé : aucun appel
        BatchOp::Event(
            Name::Word("direct"),
            vec![
                (Name::Role("agent"), Name::Word("charles brabin")),
                (Name::Role("moment"), quantity_name("d:1877-05-13", date, "18770513")),
                (Name::Role("agent"), Name::Word("charles brabin")),
                (Name::Id(polarite), Name::Id(non)),
            ],
            Some(Name::Earlier(0)),
        ),
        BatchOp::Event(
            Name::Word("direct"),
            vec![
                (Name::Role("agent"), Name::Word("charles brabin")),
                (Name::Role("moment"), quantity_name("d:1877-05-13", date, "18770513")),
                (Name::Id(polarite), Name::Id(non)),
            ],
            Some(Name::In("doc", "Fame (1936 film)")),
        ),
        BatchOp::Accumulate(Name::Word("fame"), Name::Role("alias"), Name::Word("fame"), 1),
        BatchOp::Event(Name::Word("direct"), vec![(Name::Role("agent"), Name::Word("army")), (Name::Id(polarite), Name::Word("army"))], None),
        BatchOp::Accumulate(Name::Word("army"), Name::Role("patient"), Name::Word("dam"), 2),
        BatchOp::Accumulate(Name::Earlier(1), Name::Role("patient"), Name::Word("dam"), 1), // l'opération 1 n'a pas d'id
    ];
    let results = batch.write_batch(&ops);
    assert_eq!(results[0], BatchResult::Id(doc));
    assert_eq!(results[1], BatchResult::Written);
    assert_eq!(results[4], BatchResult::Event { id: event, new: event_new });
    assert!(event_new);
    assert_eq!(results[5], BatchResult::Event { id: event_again, new: event_again_new });
    assert!(!event_again_new);
    match &results[6] {
        BatchResult::Refused(error) => assert_eq!(error.to_string(), reflexive),
        other => panic!("le lien réflexif devait être refusé : {other:?}"),
    }
    match &results[7] {
        BatchResult::Refused(error) => assert_eq!(error.to_string(), closed),
        other => panic!("la valeur fermée devait être refusée : {other:?}"),
    }
    assert_eq!(results[8], BatchResult::Written);
    assert!(matches!(results[9], BatchResult::Refused(TakalayaError::BatchReference(1))));
    assert_eq!(batch.allocated(), one.allocated());
    batch.save(&dir.join("lot.rkyv")).unwrap();
    let (left, right) = (std::fs::read(dir.join("un_a_un.rkyv")).unwrap(), std::fs::read(dir.join("lot.rkyv")).unwrap());
    assert!(left == right, "les deux bases diffèrent ({} et {} octets)", left.len(), right.len());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T12.3 `write_batch_cache_survives_batches` — À quoi ça sert (D129) : le cache des noms vit d'un lot à l'autre (la session) : une
/// date gardée au premier lot n'appelle plus `quantity` au suivant, comme le `dates_cache` de l'écrivain de Cortex ; une base rechargée
/// l'a vide.
/// Exemple : `Cached("d:1936", quantity(…))` dans deux lots : le compte de la quantité vaut 1, pas 2.
/// Ce qu'elle fait : deux lots, puis `compound_count` ; puis la base sauvée, rechargée, le même nom : la quantité est retrouvée et
/// comptée une fois de plus (le cache est vide après `load`).
#[test]
fn write_batch_cache_survives_batches() {
    let mut t = Takalaya::new("en", FAMILIES);
    t.prose().unwrap();
    let date = t.intern("date").unwrap();
    let first = t.write_batch(&[BatchOp::Resolve(quantity_name("d:1936", date, "1936"))]);
    let second = t.write_batch(&[BatchOp::Resolve(quantity_name("d:1936", date, "1936"))]);
    assert_eq!(first, second);
    let quantity = first[0].id().unwrap();
    assert_eq!(t.compound_count(quantity), Some(1));
    let dir = std::env::temp_dir().join(format!("takalaya_batch_cache_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    t.save(&dir.join("base.rkyv")).unwrap();
    let mut reloaded = Takalaya::load(&dir.join("base.rkyv")).unwrap();
    let again = reloaded.write_batch(&[BatchOp::Resolve(quantity_name("d:1936", date, "1936"))]);
    assert_eq!(again[0].id(), Some(quantity));
    assert_eq!(reloaded.compound_count(quantity), Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

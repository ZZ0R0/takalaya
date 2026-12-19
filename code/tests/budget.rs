//! Le contrôle de budget propre à Cerebro (lot A2) : un cycle A→B→A avec une sortie A→C, un
//! budget d'une arête examinée — le parcours s'arrête, le résultat est signalé incomplet, la
//! trace reste explicable et l'itération termine malgré le cycle.
#[path = "common/profile.rs"]
mod profile;
use profile::{FAMILIES, Profil};
use std::time::Instant;
use takalaya::walk::{step, step_budgeted, trace, Budget, Cursors, Frontier, Operation};
use takalaya::Takalaya;

fn cycle_base() -> Takalaya {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("a", "b", 2).unwrap();
    t.assoc_s("b", "a", 3).unwrap(); // le cycle
    t.assoc_s("a", "c", 4).unwrap(); // la sortie latérale
    t
}

/// Un budget d'une arête : le premier voisin est examiné, le parcours s'arrête et se signale.
#[test]
fn budget_une_arete_eteinte_signale() {
    let t = cycle_base();
    let a = t.id("a").unwrap();
    let cursors = Cursors { width: 10, max_depth: 3, threshold: 0.0 };
    let r = step_budgeted(t.memory(), &Frontier::start(a), &Operation::Follow(None), &cursors, Budget { max_edges: 1 });
    assert_eq!(r.edges_examined, 1);
    assert!(r.incomplete, "un budget d'une arête sur deux voisins doit se signaler");
    assert_eq!(r.frontier.partials.len(), 1);
    // déterminisme : deux exécutions donnent le même résultat
    let r2 = step_budgeted(t.memory(), &Frontier::start(a), &Operation::Follow(None), &cursors, Budget { max_edges: 1 });
    assert_eq!(r.frontier.partials, r2.frontier.partials);
}

/// Le cycle ne déborde pas : chaque pas s'arrête à max_depth, l'itération termine.
#[test]
fn cycle_termine_et_trace_explicable() {
    let t = cycle_base();
    let a = t.id("a").unwrap();
    let cursors = Cursors { width: 10, max_depth: 3, threshold: 0.0 };
    let mut f = Frontier::start(a);
    let mut pas = 0;
    for _ in 0..50 {
        let r = step_budgeted(t.memory(), &f, &Operation::Follow(None), &cursors, Budget { max_edges: 1 });
        // la trace du dernier nœud atteint est finie et se termine sur ce nœud (cycle compris)
        if let Some(p) = r.frontier.partials.first() {
            let path = trace(&r.frontier, p.node);
            assert_eq!(*path.last().unwrap(), p.node, "la trace doit se terminer sur le nœud atteint");
            assert!(path.len() <= 4, "la trace d'un cycle doit rester courte : {path:?}");
        }
        if r.frontier.partials.is_empty() {
            break;
        }
        f = r.frontier;
        pas += 1;
    }
    assert!(pas < 50, "l'itération doit terminer avant la garde");
    // sans budget, un pas unique examine tout et se tronc à la largeur
    let r = step(t.memory(), &Frontier::start(a), &Operation::Follow(None), &Cursors { width: 1, max_depth: 3, threshold: 0.0 });
    assert_eq!(r.partials.len(), 1);
}

/// Un hub de 10 000 voisins : `Closest(1)` reste borné — pas de tri complet pour retenir un.
#[test]
fn hub_borne() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for i in 0..10_000u32 {
        t.assoc_s("hub", &format!("voisin{i}"), 1).unwrap();
    }
    // chaque voisin partage son rôle avec le hub : le hub est le seul « proche »
    let hub = t.id("hub").unwrap();
    let cursors = Cursors { width: 10, max_depth: 3, threshold: 0.0 };
    let tt = Instant::now();
    let r = step_budgeted(t.memory(), &Frontier::start(hub), &Operation::Closest(1), &cursors, Budget { max_edges: 10_000 });
    assert!(tt.elapsed().as_secs() < 10, "Closest(1) sur un hub doit rester rapide");
    assert!(r.edges_examined <= 10_000);
    assert!(r.frontier.partials.len() <= 1);
}
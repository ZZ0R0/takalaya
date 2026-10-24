"""T10.1–T10.3 et T10.10 : le contrat, depuis Python (sans maturin : le .so renommé suffit).
D56 : Cortex RÉSOUT les chaînes (intern, role, vocabulary_id, candidates), puis écrit et lit PAR IDS.
D58 : Cortex choisit les numéros de famille de sa base à sa création, par leur nom.
D59 : le pont est codé après l'étape 5 ; les tests qui demandent une fonction d'une étape plus tard (7 : candidates ;
10 pas 2 : accumulate_in_family, weight_in_family, links_in_family) sont SAUTÉS tant que cette fonction n'est pas exposée,
et passent d'eux-mêmes quand elle arrive. T10.5 vérifie en plus les primitives du parcours (étape 5) à travers le pont.

Construire le module :  cargo build --release --features python && cp target/release/libtakalaya.so tests/python/takalaya.so
Lancer :                python3 tests/python/test_takalaya.py
"""
import sys, os, tempfile
sys.path.insert(0, os.path.dirname(__file__))
import takalaya as tk

FAMILIES = dict(structure=0, stats=1, nature=2, derived=3)

def t10_01():
    m = tk.Takalaya("fr", **FAMILIES)
    math, science, assoc = m.intern("math"), m.intern("science"), m.vocabulary_id("assoc")
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, science, 3)
    assert m.weight(math, assoc, science) == 5
    assert m.links_all(math) == [(science, 5)] and m.name(science) == "science"

def t10_02():
    m = tk.Takalaya("fr", **FAMILIES)
    try: m.intern(""); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "vide" in str(e)
    x, assoc = m.intern("x"), m.vocabulary_id("assoc")
    try: m.accumulate(x, assoc, x, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "réflexif" in str(e)
    try: m.number("abc"); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "numérique" in str(e)

def t10_03():
    m = tk.Takalaya("fr", **FAMILIES)
    math, physique, science, calcul = (m.intern(w) for w in ("math", "physique", "science", "calcul"))
    assoc = m.vocabulary_id("assoc")
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, calcul, 3); m.accumulate(physique, assoc, science, 4); m.accumulate(physique, assoc, calcul, 1)
    c = m.closests(math); assert c[0][0] == physique and abs(c[0][1] - (4/3 + 0.75)) < 1e-5
    assert m.notion_count() == 4 and m.global_links_count() == 4
    p = os.path.join(tempfile.gettempdir(), "takalaya_py.rkyv"); m.save(p); back = tk.Takalaya.load(p); os.remove(p)
    assert back.weight_all(math, calcul) == 3 and "math\n" in back.to_text()
    build, army, dam = m.intern("build"), m.intern("army"), m.intern("dam")
    agent, patient = m.role("agent"), m.role("patient")
    e = m.event(build, [(agent, army), (patient, dam)])
    assert m.render(e) == "build{agent: army, patient: dam}" and m.has_nature(build, m.vocabulary_id("verbe"))
    assert m.matching(build, [(patient, dam)], [], []) == [e]
    assert m.weight(army, agent, build) == 1
    assert m.find(build, [(patient, dam), (agent, army)]) == e and m.head(e) == build and m.parts(e) == [(agent, army), (patient, dam)]
    assert m.compound_count(e) == 1 and m.is_compound(e) and not m.is_compound(army)
    if hasattr(m, "candidates"):                                   # étape 7
        assert m.candidates("fr", "army") == [(army, 1)]
    else:
        print("  (candidates : étape 7, sauté)")

def t10_04_scope():
    """Étape 4 à travers le pont : portée, quantités, traces, surface."""
    m = tk.Takalaya("fr", **FAMILIES)
    non, possible, aucun = m.vocabulary_id("non"), m.vocabulary_id("possible"), m.vocabulary_id("aucun")
    polarite, modalite, quant = m.vocabulary_id("polarité"), m.vocabulary_id("modalité"), m.vocabulary_id("quant")
    dog, fly, agent = m.intern("dog"), m.intern("fly"), m.role("agent")
    dogs = m.group(dog, [(quant, aucun)])
    e = m.event(fly, [(agent, dogs), (modalite, possible), (polarite, non)])
    assert m.is_negated(e) and m.modality(e) == possible and m.quantifier(dogs) == aucun and m.tense(e) is None
    assert m.matching(fly, [(agent, dog)], [(polarite, non)], []) == []
    kg, weight, lynx = m.intern("kg"), m.role("weight"), m.intern("lynx")
    q20, q25 = m.quantity(kg, m.number("20")), m.quantity(kg, m.number("25"), None)
    assert q20 == m.quantity(kg, m.number("20")) and m.render(q20) == "kg{valeur: 20}" and m.numeric(m.number("20")) == 20.0
    m.accumulate(lynx, weight, q20, 3); m.accumulate(lynx, weight, q25, 1)
    assert m.mean_quantity(lynx, weight) == (21.25, kg) and len(m.quantities(lynx, weight)) == 2
    fr = m.lang("fr"); assert fr == 1
    for _ in range(3): m.add_trait(e, fr, 0, 1)
    assert m.traits(e, fr, 0) == {1: 3} and m.traits(e, fr, 1) is None
    m.mark_seen(e, 1000); m.mark_seen(e, 900); assert m.seen(e) == (900, 1000)
    assert m.weight_recent(e, 1000, 365) == 1.0
    m.add_provenance(e, m.intern("doc0.txt")); m.add_provenance(e, m.intern("doc0.txt")); assert len(m.provenance(e)) == 1
    m.set_surface(e, "en", "No dog can fly"); m.set_surface(e, "en", "Dogs cannot fly")
    assert m.surface(e, "en") == "No dog can fly" and m.surface(e, "de") is None

def t10_05_walk():
    """Étape 5 à travers le pont : step, trace, proximité, motifs, compare, plan, fill."""
    m = tk.Takalaya("fr", **FAMILIES)
    assoc = m.vocabulary_id("assoc")
    for s, o, w in [("lynx", "forest", 3), ("lynx", "prey", 2), ("lynx", "fur", 4), ("lynx", "claw", 2),
                    ("cat", "fur", 5), ("cat", "claw", 3), ("cat", "mouse", 4),
                    ("wolf", "forest", 4), ("wolf", "prey", 5), ("wolf", "pack", 3)]:
        m.accumulate(m.intern(s), assoc, m.intern(o), w)
    hunt, agent, patient = m.intern("hunt"), m.role("agent"), m.role("patient")
    lynx, cat, wolf, mouse, deer = (m.intern(w) for w in ("lynx", "cat", "wolf", "mouse", "deer"))
    for _ in range(6): m.event(hunt, [(agent, cat), (patient, mouse)])
    for _ in range(5): m.event(hunt, [(agent, wolf), (patient, deer)])
    f1 = m.step(tk.Frontier.start(lynx), "closest", 2, width=10, max_depth=3, threshold=0.0)
    assert [p[0] for p in f1.partials()] == [cat, wolf] and len(f1) == 2
    f2 = m.step(f1, "follow", agent, width=10, max_depth=3, threshold=0.0)
    (node, depth, score, motif), = f2.partials()
    assert node == hunt and depth == 2 and score > 0 and motif == [m.vocabulary_id("≈"), agent]
    assert m.trace(f2, hunt) == [lynx, cat, hunt] and m.trace_roles(f2, hunt) == [(lynx, m.vocabulary_id("≈"), cat), (cat, agent, hunt)]
    assert m.proximity(lynx, [m.intern("forest"), m.intern("fur")]) == 7.0
    try: m.step(f1, "teleport", None, width=1, max_depth=1, threshold=0.0); raise AssertionError("aucune exception")
    except ValueError: pass
    m.set_motif([m.vocabulary_id("≈"), agent], None, 0.8)
    (roles, head, confidence), = m.motifs(); assert roles == [m.vocabulary_id("≈"), agent] and head is None and abs(confidence - 0.8) < 1e-6   # f32
    m.set_motif([m.vocabulary_id("≈"), agent], None, 1.0); assert m.motifs() == []
    kg, weight, cheetah = m.intern("kg"), m.role("weight"), m.intern("cheetah")
    m.accumulate(lynx, weight, m.quantity(kg, m.number("20")), 1); m.accumulate(cheetah, weight, m.quantity(kg, m.number("50")), 1)
    assert m.compare(lynx, cheetah, weight, 3) == "less" and m.compare(cheetah, lynx, weight, 3) == "greater" and m.compare(cat, lynx, weight, 3) == "unknown"
    requires, mean_col, read_rows, sum_ = m.role("requires"), m.intern("mean_col"), m.intern("read_rows"), m.intern("sum")
    m.accumulate(mean_col, requires, read_rows, 5); m.accumulate(mean_col, requires, sum_, 4); m.accumulate(read_rows, requires, mean_col, 1)
    tree = m.plan(mean_col, [requires], 4)
    assert tree.node == mean_col and [c.node for c in tree.children] == [read_rows, sum_] and tree.children[0].children == []
    manger, chat, renard, souris, lapin = (m.intern(w) for w in ("manger", "chat", "renard", "souris", "lapin"))
    for _ in range(340): m.event(manger, [(agent, chat), (patient, souris)])
    for _ in range(80): m.event(manger, [(agent, renard), (patient, lapin)])
    m.link_derived(renard, m.vocabulary_id("≈"), chat, 0.9)
    (similar, confidence), = m.derived(renard, m.vocabulary_id("≈")); assert similar == chat and abs(confidence - 0.9) < 1e-6
    verdict, yes, no, paths = m.fill(manger, [(agent, renard), (patient, souris)], width=10, max_depth=3, threshold=0.0)
    assert verdict == "yes" and yes > 0 and no == 0 and paths[0][2] is True and paths[0][0][0] == (renard, m.vocabulary_id("≈"), chat)
    assert m.fill(manger, [(agent, lapin), (patient, deer)], width=10, max_depth=3, threshold=0.0)[0] == "unknown"

def t10_10():
    """Une famille LIBRE depuis Python ; une famille déclarée refusée ; la base dit ses familles."""
    m = tk.Takalaya("fr", structure=7, stats=5, nature=3, derived=1)
    assert m.families() == {"structure": 7, "stats": 5, "nature": 3, "derived": 1}
    if not hasattr(m, "accumulate_in_family"):                     # étape 10 pas 2
        print("  (familles libres : étape 10 pas 2, sauté)"); return
    report, army, cite = m.intern("rapport_2026"), m.intern("army"), m.role("cite")
    m.accumulate_in_family(report, 4, cite, army, 2)
    assert m.weight_in_family(report, 4, cite, army) == 2 and m.links_in_family(report, 4, cite) == [(army, 2)]
    assert m.weight(report, cite, army) is None
    try: m.accumulate_in_family(report, 5, cite, army, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "famille déclarée" in str(e)

for t in (t10_01, t10_02, t10_03, t10_04_scope, t10_05_walk, t10_10): t(); print(t.__name__, "ok")
